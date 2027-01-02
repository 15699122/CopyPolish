# CopyPolish 开发者生态集成指南

本文说明如何将 `copypolish`（独立轻量纯 CLI 二进制）或 `copypolish-tui`（含交互式终端界面的兼容二进制）集成到 `pre-commit`、GitHub Actions / GitLab CI、VS Code 与 Obsidian 工作流中。CLI 全部参数定义见 [../README.md](../README.md#终端版)。

## 1. 准备 `copypolish` / `copypolish-tui` 可执行文件

在本地或 CI 中集成前，优先推荐使用独立的轻量纯 CLI 二进制 `copypolish`（零 Tauri / GTK / TUI 依赖）；若同时需要交互式终端界面或沿用 `.pre-commit-hooks.yaml` 默认入口，则使用 `copypolish-tui`（两者非交互 CLI 参数与退出码 100% 一致）：

- **方式 A：从 GitHub Releases 下载预构建产物**
  - **独立纯 CLI（推荐 CI / 脚本）**：
    - Linux：`CopyPolish-cli-linux-x86_64.7z`（内含 `copypolish`）
    - Windows：`CopyPolish-cli-windows-x64.7z`（内含 `copypolish.exe`）
  - **交互式 TUI + 兼容 CLI**：
    - Linux：`CopyPolish-tui-linux-x86_64.7z`（内含 `copypolish-tui`）
    - Windows：`CopyPolish-tui-windows-x64.7z`（内含 `CopyPolish-tui.exe`）
  - 下载后建议同时获取同版本的 `SHA256SUMS` 校验完整性，再解压并放到 `PATH` 目录。
- **方式 B：从源码安装（需 Rust 工具链，版本见根目录 `rust-toolchain.toml`）**

```bash
# 独立纯 CLI（无需 GTK / WebKitGTK / Ratatui）
cargo install --path src-tauri --no-default-features --features simplified-trad-conversion --bin copypolish

# 交互式 TUI + 兼容 CLI
cargo install --path src-tauri --features tui --bin copypolish-tui
```

确认安装与可用规则/预设：

```bash
copypolish --list-rules
copypolish --list-presets
```

---

## 2. 项目级配置与 `pre-commit` 集成

### 2.1 固定团队排版规范（`rules.yaml`）

在目标项目根目录放置一份受版本控制的 `rules.yaml`（可由桌面端导出或手工维护），并在所有自动化命令中通过 `--config ./rules.yaml` 显式加载，避免不同开发机上的个人全局配置导致结果漂移：

```yaml
enabled:
  - spacing.cjk-latin
  - spacing.cjk-number
  - spacing.number-unit
  - spacing.temperature-cjk
  - spacing.no-space-around-fw-punct
  - punctuation.fullwidth-cjk
  - punctuation.no-repetition
  - text.halfwidth-digits
  - text.ascii-punct-in-latin
replacements: []
conversion: none
```

> 说明：`--config <路径>` 采用严格校验策略（拒绝符号链接 / Windows reparse point、超过 2 MiB、非 UTF-8 或非法 YAML），文件缺失或格式错误时直接以退出码 `2` 失败，绝不静默回退默认规则。若希望完全忽略本机配置并使用内置默认规则，可改用 `--no-config`（与 `--config` 互斥）。

### 2.2 使用根目录 `.pre-commit-hooks.yaml`

本仓库根目录提供了 [.pre-commit-hooks.yaml](../.pre-commit-hooks.yaml)。由于 `Cargo.toml` 位于 `src-tauri/` 而非仓库根目录，钩子采用 `language: system` 直接调用 `PATH` 中的 `copypolish` 或 `copypolish-tui`，避免 `pre-commit` 现场拉取 Rust 工具链编译。

内置四个钩子（默认匹配 `\.(md|markdown|mdx|txt|rst|adoc|tex|typ)$`），**优先推荐使用轻量独立 CLI 钩子 `copypolish-cli-check` / `copypolish-cli-fix`**；既有 `copypolish-check` / `copypolish-fix` 保持 100% 向后兼容：

| Hook ID | 执行命令 | 用途 |
| --- | --- | --- |
| `copypolish-cli-check`（推荐） | `copypolish --check --diff` | 使用独立轻量 CLI 只读校验并输出 unified diff；有需排版文件时退出码 `1` 拦截提交 |
| `copypolish-cli-fix`（推荐） | `copypolish --in-place` | 使用独立轻量 CLI 就地原子写回；无改动文件跳过写入且不修改 mtime |
| `copypolish-check`（兼容） | `copypolish-tui --check --diff` | 沿用 `copypolish-tui` 只读校验并输出 unified diff |
| `copypolish-fix`（兼容） | `copypolish-tui --in-place` | 沿用 `copypolish-tui` 就地原子写回 |

在目标项目的 `.pre-commit-config.yaml` 中引用，并通过 `args` 按需追加 `--config`、`--preset` 或 `--conversion`：

```yaml
repos:
  - repo: https://github.com/15699122/CopyPolish
    rev: v0.9.0  # 请替换为实际发布 tag 或提交 SHA
    hooks:
      # 方案 A：仅检查并打印 diff（推荐用于 CI / 严格提交门禁）
      - id: copypolish-cli-check
        args:
          - --config
          - ./rules.yaml
          # 可选：覆盖预设或简繁转换
          # - --preset
          # - technical-docs
          # - --conversion
          # - s2twp

      # 方案 B：提交前自动就地修复（按需与方案 A 二选一）
      # - id: copypolish-cli-fix
      #   args:
      #     - --config
      #     - ./rules.yaml
```

安装并试运行：

```bash
pre-commit install
pre-commit run --all-files copypolish-cli-check
```

---

## 3. CI 质检集成

### 3.1 GitHub Actions 工作流模板

以下模板从 GitHub Release 下载固定版本的轻量纯 CLI 资产 `CopyPolish-cli-linux-x86_64.7z` 与 `SHA256SUMS`，先执行 SHA-256 校验再解压运行 `--check --diff --stats=json`：

```yaml
name: Docs CopyPolish Check

on:
  pull_request:
    paths:
      - "docs/**"
      - "README.md"
      - "rules.yaml"

permissions:
  contents: read

jobs:
  copypolish:
    name: Check Chinese copywriting
    runs-on: ubuntu-latest
    env:
      COPYPOLISH_VERSION: v0.9.0  # 请替换为目标 Release tag
    steps:
      - uses: actions/checkout@v4

      - name: Download and verify copypolish
        run: |
          set -euo pipefail
          BASE_URL="https://github.com/15699122/CopyPolish/releases/download/${COPYPOLISH_VERSION}"
          ARCHIVE="CopyPolish-cli-linux-x86_64.7z"
          curl -fsSL -o "${ARCHIVE}" "${BASE_URL}/${ARCHIVE}"
          curl -fsSL -o SHA256SUMS "${BASE_URL}/SHA256SUMS"
          grep "  ${ARCHIVE}\$" SHA256SUMS | sha256sum -c -
          7z x "${ARCHIVE}" -o"$RUNNER_TEMP/copypolish" -y >/dev/null
          chmod +x "$RUNNER_TEMP/copypolish/copypolish"
          echo "$RUNNER_TEMP/copypolish" >> "$GITHUB_PATH"

      - name: Run CopyPolish check with diff and JSON stats
        run: |
          # 与 --diff 共存时，unified diff 输出到 stdout，--stats=json 统计输出到 stderr
          copypolish \
            --config ./rules.yaml \
            --check \
            --diff \
            --stats=json \
            docs/ README.md
```

> 提示：若只需要纯 JSON 报告供 `jq` 或后续步骤解析，去掉 `--diff` 即可——无正文输出且无 `--diff` 时，`--stats=json` 会直接输出到 `stdout`：
>
> ```bash
> copypolish-tui --config ./rules.yaml --check --stats=json docs/ README.md > copypolish-report.json
> ```

### 3.2 GitLab CI 作业模板

```yaml
docs:copypolish:
  stage: test
  image: debian:bookworm-slim
  variables:
    COPYPOLISH_VERSION: "v0.9.0"
  before_script:
    - apt-get update && apt-get install -y --no-install-recommends curl ca-certificates p7zip-full
    - BASE_URL="https://github.com/15699122/CopyPolish/releases/download/${COPYPOLISH_VERSION}"
    - curl -fsSL -o CopyPolish-tui-linux-x86_64.7z "${BASE_URL}/CopyPolish-tui-linux-x86_64.7z"
    - curl -fsSL -o SHA256SUMS "${BASE_URL}/SHA256SUMS"
    - grep "  CopyPolish-tui-linux-x86_64.7z\$" SHA256SUMS | sha256sum -c -
    - 7z x CopyPolish-tui-linux-x86_64.7z -o/usr/local/bin -y >/dev/null
    - chmod +x /usr/local/bin/copypolish-tui
  script:
    - copypolish-tui --config ./rules.yaml --check --diff docs/ README.md
```

---

## 4. VS Code Tasks（`.vscode/tasks.json`）

在工作区 `.vscode/tasks.json` 中配置以下任务，即可通过 `Ctrl/Cmd + Shift + P` → `Tasks: Run Task` 格式化当前文档或校验整个文档目录：

```json
{
  "version": "2.0.0",
  "tasks": [
    {
      "label": "CopyPolish: 格式化当前文件",
      "type": "shell",
      "command": "copypolish-tui",
      "args": [
        "--in-place",
        "--config",
        "${workspaceFolder}/rules.yaml",
        "${file}"
      ],
      "presentation": {
        "reveal": "silent",
        "panel": "shared"
      },
      "problemMatcher": []
    },
    {
      "label": "CopyPolish: 校验文档目录（含 Diff）",
      "type": "shell",
      "command": "copypolish-tui",
      "args": [
        "--check",
        "--diff",
        "--config",
        "${workspaceFolder}/rules.yaml",
        "${workspaceFolder}/docs"
      ],
      "presentation": {
        "reveal": "always",
        "panel": "shared"
      },
      "problemMatcher": []
    }
  ]
}
```

> 若项目根目录没有 `rules.yaml`，可将 `"--config", "${workspaceFolder}/rules.yaml"` 替换为 `"--no-config"`，或直接省略以沿用本机共享的桌面端 `rules.yaml`。

---

## 5. Obsidian Shell Commands 集成

安装 Obsidian 社区插件 **Shell commands** 后，可按需添加以下两条命令并绑定快捷键：

1. **就地排版当前笔记**（保存后执行，Obsidian 会自动重新加载文件）：

```bash
copypolish-tui --in-place "{{file_path:absolute}}"
```

若希望固定使用仓库或 Vault 内的配置文件，或叠加预设/简繁转换：

```bash
copypolish-tui --in-place --config "{{vault_path}}/rules.yaml" --preset technical-docs "{{file_path:absolute}}"
```

2. **一键清洗系统剪贴板**（从网页、PDF 或学术工具复制后，先清洗再粘贴进笔记）：

```bash
copypolish-tui --clipboard --preset pdf-cleaning
```

> 安全边界：`--clipboard` 带有 `1 MiB` UTF-8 保护阈值；剪贴板为空、非纯文本（如图片/文件）或排版后无变化时均不会覆写原剪贴板。

---

## 6. 退出码与输出流速查

| 退出码 | 含义 |
| --- | --- |
| `0` | 执行成功（`--check` 模式下表示全部输入无需改动；`--list-rules` / `--list-presets` 查询成功） |
| `1` | 仅在 `--check` 模式下出现，表示至少一个输入需要排版改动 |
| `2` | 参数解析或互斥冲突、`--config` 缺失或非法 YAML、符号链接 / reparse point 拒绝、IO/UTF-8 错误、`--no-default-features` 下请求非 `none` 简繁转换或引擎报错 |

**`--stats` / `--stats=json` 输出流规则**：

- **无正文输出且无 `--diff`**（如 `--check --stats=json`、`--in-place --stats=json`、`--clipboard --stats=json`）：输出到 `stdout`，便于直接管道给 `jq`；
- **与正文输出或 `--diff` 共存**：输出到 `stderr`，避免污染格式化正文或 unified diff patch。
