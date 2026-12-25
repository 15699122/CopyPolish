# Windows 本地构建与 .7z 打包（roadmap §3 / docs/release/manual-release.md）。
#
# 约束：
# - 必须在干净的发布工作区运行（git status 无任何改动）；
# - 不创建 tag、不推送、不上传 Release；产物写入被忽略的 dist\；
# - Windows 资产必须在 Windows 上构建（本项目不配置交叉编译）；
# - 需要 7-Zip CLI（7z.exe）在 PATH 中。
#
# 用法（在仓库根目录的 PowerShell 中）：
#   .\scripts\build_release_local.ps1 <vX.Y.Z[-suffix]> [-SkipVerify]
#
# 示例：
#   .\scripts\build_release_local.ps1 v0.5.0

param(
    [Parameter(Mandatory = $true)]
    [string]$Tag,
    [switch]$SkipVerify
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
Set-Location $RepoRoot

Write-Host "== 检查干净发布工作区 =="
$dirty = git status --porcelain
if ($dirty) {
    Write-Error "工作区存在未提交改动。请在独立的发布 worktree 中执行（见 docs/release/manual-release.md 第 3 节）。"
}

Write-Host "== 同步 tag 完整版本 ($Tag) =="
python3 "$RepoRoot\scripts\prepare_release_version.py" $Tag

if (-not $SkipVerify) {
    Write-Host "== 发布前统一验证（与 CI 对齐）=="
    python3 "$RepoRoot\scripts\verify.py" --profile release --tag $Tag
}
else {
    Write-Host "== 跳过验证（-SkipVerify）=="
}

Write-Host "== 构建 Windows 便携 exe =="
npm ci --prefix frontend
npm run tauri --prefix frontend -- build --no-bundle

$ExePath = "src-tauri\target\release\chinese-copywriting-formatter.exe"
if (-not (Test-Path $ExePath)) {
    Write-Error "找不到构建产物: $ExePath"
}

Write-Host "== 收集 exe 与旁置 DLL 到 staging 根目录 =="
$Staging = Join-Path $PWD "windows-portable-staging"
if (Test-Path $Staging) { Remove-Item -Recurse -Force $Staging }
New-Item -ItemType Directory -Path $Staging | Out-Null

Copy-Item $ExePath (Join-Path $Staging "CopyPolish.exe")

# 与 build_windows_gitlab.ps1 一致：构建输出同目录存在的旁置 DLL 一并复制进 staging 根目录。
$BuildDir = Split-Path -Parent $ExePath
Get-ChildItem -Path $BuildDir -Filter *.dll | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $Staging $_.Name)
}

Write-Host "== 在 staging 目录内部压缩为 .7z（根目录直接包含 exe）=="
$SevenZip = Get-Command 7z.exe -ErrorAction SilentlyContinue
if (-not $SevenZip) {
    Write-Error "未找到 7z.exe。请安装 7-Zip 并确保其在 PATH 中。"
}
$DistDir = Join-Path $PWD "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$Archive = Join-Path $DistDir "CopyPolish-windows-x64.7z"
if (Test-Path $Archive) { Remove-Item -Force $Archive }

Push-Location $Staging
try {
    & 7z.exe a -t7z $Archive * | Out-Host
    if ($LASTEXITCODE -ne 0) { Write-Error "7z 压缩失败，退出码 $LASTEXITCODE" }
}
finally {
    Pop-Location
}

Copy-Item (Join-Path $Staging "CopyPolish.exe") (Join-Path $DistDir "CopyPolish.exe")
Remove-Item -Recurse -Force $Staging

Write-Host "== 构建并打包 Windows TUI 独立资产 =="
cargo build `
    --manifest-path "$RepoRoot\src-tauri\Cargo.toml" `
    --features tui `
    --release `
    --bin copypolish-tui
$TuiExe = Join-Path $RepoRoot "src-tauri\target\release\copypolish-tui.exe"
if (-not (Test-Path $TuiExe)) {
    Write-Error "找不到 TUI 构建产物: $TuiExe"
}
$TuiStaging = Join-Path $PWD "windows-tui-staging"
if (Test-Path $TuiStaging) { Remove-Item -Recurse -Force $TuiStaging }
New-Item -ItemType Directory -Force -Path $TuiStaging | Out-Null
Copy-Item $TuiExe (Join-Path $TuiStaging "CopyPolish-tui.exe")
$TuiArchive = Join-Path $DistDir "CopyPolish-tui-windows-x64.7z"
if (Test-Path $TuiArchive) { Remove-Item -Force $TuiArchive }
Push-Location $TuiStaging
try {
    & 7z.exe a -t7z -mx=9 $TuiArchive "CopyPolish-tui.exe" | Out-Host
    if ($LASTEXITCODE -ne 0) { Write-Error "7z (TUI) 压缩失败，退出码 $LASTEXITCODE" }
}
finally {
    Pop-Location
}
Remove-Item -Recurse -Force $TuiStaging

Write-Host "== 构建并打包 Windows 独立纯 CLI 资产（零 desktop / 零 TUI）=="
cargo build `
    --manifest-path "$RepoRoot\src-tauri\Cargo.toml" `
    --no-default-features `
    --features simplified-trad-conversion `
    --release `
    --bin copypolish
$CliExe = Join-Path $RepoRoot "src-tauri\target\release\copypolish.exe"
if (-not (Test-Path $CliExe)) {
    Write-Error "找不到独立 CLI 构建产物: $CliExe"
}
$CliStaging = Join-Path $PWD "windows-cli-staging"
if (Test-Path $CliStaging) { Remove-Item -Recurse -Force $CliStaging }
New-Item -ItemType Directory -Path $CliStaging | Out-Null
Copy-Item $CliExe (Join-Path $CliStaging "copypolish.exe")
$CliArchive = Join-Path $DistDir "CopyPolish-cli-windows-x64.7z"
if (Test-Path $CliArchive) { Remove-Item -Force $CliArchive }
Push-Location $CliStaging
try {
    & 7z.exe a -t7z -mx=9 $CliArchive "copypolish.exe" | Out-Host
    if ($LASTEXITCODE -ne 0) { Write-Error "7z (CLI) 压缩失败，退出码 $LASTEXITCODE" }
}
finally {
    Pop-Location
}
Remove-Item -Recurse -Force $CliStaging

Write-Host "== 校验产物（Windows 平台资产）=="
& python3 "$RepoRoot\scripts\verify_release_assets.py" $Tag --dist-dir $DistDir --platform windows
if ($LASTEXITCODE -ne 0) {
    Write-Error "Windows 资产校验失败"
}
