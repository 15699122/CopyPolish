# Windows 平台验证记录

本文是 CopyPolish 的 Windows 平台验证记录文档，承载**流程落地参数、验证清单、状态标记和每次 Windows 验证的实际结果**。

- 流程规范：[../../AGENTS.md](../../AGENTS.md) 第 5 节（代理操作规则）与 [../development/cross-platform-validation.md](../development/cross-platform-validation.md)（规则正文与落地参数）；
- 验证队列与集中验证计划：本文 §4（由 [../development/cross-platform-validation.md](../development/cross-platform-validation.md) §16 与 `AGENTS.md` §6 规定）；
- 命令级执行步骤、通过条件、artifact 与清理要求：[../windows-e2e-runbook.md](../windows-e2e-runbook.md)；
- 测试层次与平台边界：[../testing.md](../testing.md) §2.2 / §2.3 / §7；
- 发布前 Windows 验收：[../release/manual-release.md](../release/manual-release.md) §6.1；
- 历史验收快照：[../archive/validation/windows-2026-09.md](../archive/validation/windows-2026-09.md)（只读历史，不承载新任务）。

本文不复制 Runbook 的命令细节，也不把巨大日志复制进正文；只记录验证项目、状态、命令、关键结果和错误摘要，并保留日志/artifact 的本地路径。

## 1. Source of Truth 与同步约定

| 角色 | 位置 | 说明 |
| --- | --- | --- |
| 同步源 | Linux 项目目录（本仓库根） | 源代码、项目状态和项目文档的主要事实来源；也是验证记录的保存位置 |
| 同步目标 | `E:\Shiraishi\VSCode Workspace\chinese_copywriting_formatter`（WSL 侧 `/mnt/e/Shiraishi/VSCode Workspace/chinese_copywriting_formatter`） | 仅作为 Windows 验证工作副本 |

- 同步方向固定为 Linux → Windows，单向执行；除本验证文档外，不把 Windows 工作副本中的代码反向同步回 Linux 项目。
- 同步内容与排除项按 [../development/cross-platform-validation.md](../development/cross-platform-validation.md) §7、`AGENTS.md` §5.7 和仓库 [`.gitignore`](../../.gitignore) 判定。不应同步：`node_modules`、`.venv`、`src-tauri/target`、`src-tauri/gen`、`frontend/dist`、`e2e/artifacts`、`e2e/settings-*`、`secrets/`、明文凭据、`.vscode/`、`.codex/` 等机器本地或可再生内容。
- 同步前必须先按 `AGENTS.md` §5.7（同步前检查）核对 Linux 源状态与 Windows 目标目录，不无条件删除未知文件，不覆盖 Windows 本地配置。
- **2026-09-15 观察到的目标状态**：该目录是 `dev` 分支的 Git checkout（HEAD `ac92636`，2026-09-01），并已存在大量本地未提交改动（源文件与文档已被覆盖为较新的 Linux 内容）。它不构成一个干净的 Git commit，因此任何基于该副本的验证都必须在记录中说明“包含 working tree changes”。

## 2. 状态标记

记录中只使用以下状态，禁止用含糊措辞代替：

| 状态 | 含义 |
| --- | --- |
| `PASS` | 实际执行并通过，有命令输出、计数或 artifact 支持 |
| `FAIL` | 实际执行且失败，必须记录关键错误 |
| `BLOCKED` | 因前置失败、依赖不可用或环境缺失而无法执行，必须写明依赖关系 |
| `NOT RUN` | 本轮未计划或主动未执行，必须写明原因 |
| `NOT APPLICABLE` | 当前项目或该 Windows 环境不适用，必须写明判定依据 |

附加约束：runner 出现 `exitCode=0` 但 `finished=0` 时只能记为未完成，不得记为 `PASS`。

Computer Use / GUI automation 不可用导致的**无法执行**不是功能失败：应标记 `BLOCKED` 并记录 `Blocker: COMPUTER_USE_UNAVAILABLE`，不得记为 `FAIL` / `PASS` / `NOT_APPLICABLE`。处理规则（分类、一次性重试、继续独立验证、非 GUI 替代、人工队列）见 [../development/cross-platform-validation.md](../development/cross-platform-validation.md) §17；本项目的人工测试步骤记录在 §4.6。

本节标记描述**单次验证项目**的执行结果；任务级生命周期状态（`IMPLEMENTED` → `LINUX_VERIFIED` → `WINDOWS_VERIFICATION_PENDING` → `WINDOWS_PASS`，失败回流见下）见 [../development/cross-platform-validation.md](../development/cross-platform-validation.md) §4。Windows 验证失败后的处理流程（Linux 修复、regression、状态回到 `WINDOWS_VERIFICATION_PENDING`）见同文档 §10。

## 3. Windows 验证清单与适用性

清单来源为项目自身文档，不新增无依据的验证项。

### 3.1 Required（项目文档明确要求的 Windows 门禁）

| ID | 验证项目 | 执行命令（PowerShell 7，项目根目录） | 通过条件 | 依据 |
| --- | --- | --- | --- | --- |
| W1 | 依赖安装与 E2E 类型检查 | `npm ci --prefix frontend`；`npm ci --prefix e2e`；`npm run typecheck --prefix e2e` | 退出码均为 0 | testing.md §2.3、§7.0-2 |
| W2 | 默认 embedded GUI 完整回归 | `npm run build:app --prefix e2e`；`npm run test --prefix e2e -- --spec specs/selection-and-persistence.spec.ts` | 3/3 passing；默认构建 capability=false、简繁归一化为 `conversion: none` | testing.md §2.2 门禁 1 |
| W3 | 简繁 feature GUI | `npm run build:app:simplified-trad --prefix e2e`；`npm run test --prefix e2e -- --spec specs/simplified-trad-conversion.spec.ts` | 2/2 passing；日志含 `Additional Cargo features: simplified-trad-conversion`；s2t/t2s 真实输出 | testing.md §2.2 门禁 2 |
| W4 | 标准 W3C provider 兼容性 smoke | `npm run build:app:webdriver --prefix e2e`；`npm run test:webdriver --prefix e2e` | `specs/w3c/smoke.spec.ts` 完成 session、主窗口、一次格式化、一次设置保存、退出与清理 | testing.md §2.2 门禁 3 |
| W5 | Windows MSVC Rust/TUI 编译与测试 | `cargo test --manifest-path src-tauri/Cargo.toml --features tui` | 退出码 0、0 failed，无平台条件编译错误 | testing.md §2.2 门禁 4 |
| W6 | 设置故障、ACL、artifact 与 transcript | `npm run test:corrupt-settings --prefix e2e`；`npm run test:acl-settings --prefix e2e`；`npm run test:gui-visual-artifacts --prefix e2e`；`npm run test:tui-transcript --prefix e2e` | 3/3、1/1、1/1、4/4；ACL 测试的 deny ACE 已恢复 | testing.md §2.2 门禁 5 |
| W7 | 发布资产启动 smoke | `.\scripts\build_release_local.ps1 <vX.Y.Z[-suffix]>`，随后启动 `CopyPolish.exe` 与 `CopyPolish-tui.exe` | 一次真实格式化、设置保存/重启恢复、剪贴板、退出检查；TUI raw-mode、粘贴、OSC 52、保存/退出；资产无 fixture/日志/`node_modules` 混入 | manual-release §6.1 步骤 1–3 |
| W8 | 发布资产校验 | `python3 scripts/verify_release_assets.py <tag> --dist-dir dist/windows --platform windows`；最终汇总目录执行 `--platform all` 与 `sha256sum -c SHA256SUMS` | 无校验错误；`--include-metadata` 用于最终汇总校验 | testing.md §2.2 门禁 6、manual-release §6.1 步骤 4 |

### 3.2 Applicable（按本次变更范围决定是否执行）

| ID | 验证项目 | 执行命令 | 触发条件 |
| --- | --- | --- | --- |
| A1 | Linux 侧同等门禁在 Windows 复跑 | `python3 scripts/verify.py --profile checks` / `frontend` / `rust` | 变更涉及文档、前端或 Rust 引擎 |
| A2 | embedded provider 全量 spec | `npm run test --prefix e2e` | 变更涉及 GUI 交互、设置或 IPC |
| A3 | 设置重启恢复 | `npm run test:restart-settings --prefix e2e` | 变更涉及设置持久化或 capability 归一化 |
| A4 | 失败 artifact 完整性 probe | `npm run test:artifact-probe --prefix e2e` | 变更涉及 E2E artifact、诊断或 runner |
| A5 | 设置控制台与 React act warning | `npm run test:settings-shortcut-console --prefix e2e` | 变更涉及设置窗口、快捷键或 React 版本 |
| A6 | Windows Terminal 交互 artifact | `npm run test:tui-terminal-artifact --prefix e2e` | 变更涉及 TUI 渲染、raw-mode、OSC 52、字体或 emoji 宽度 |
| A7 | TUI release binary 构建 | `cargo build --manifest-path src-tauri/Cargo.toml --features tui --release --bin copypolish-tui` | 需要真实终端或发布 smoke |
| A8 | 本地 artifact 清理 | `python3 scripts/clean.py --generated` | 每轮验证结束后（结果已写入文档） |

### 3.3 NOT APPLICABLE / 项目决定跳过

| 验证项目 | 判定 | 依据 |
| --- | --- | --- |
| GUI DPI 自动矩阵（100%/125%/150%） | `NOT APPLICABLE`：项目决定跳过，不纳入自动化门禁；125%/150% 人工 GUI 检查按历史记录已完成 | windows-e2e-runbook.md §3、§1.2 |
| GitLab Windows 可选 E2E stage | `NOT APPLICABLE`：项目决定不配置、不运行；不得记为通过 | windows-e2e-runbook.md §5 |
| 安装器 / MSI 校验 | `NOT APPLICABLE`：产品为免安装便携版，不生成任何安装器 | README、manual-release §6 |
| 交叉编译产物 | `NOT APPLICABLE`：项目未配置交叉编译，Windows 资产必须在 Windows 原生构建 | manual-release §1 / §6 |
| 独立代码生成步骤 | `NOT APPLICABLE`：仓库无独立 codegen 步骤；`src-tauri/gen/` 是 Tauri 构建生成物 | development.md、`.gitignore` |
| 网络 / 外部服务集成 | `NOT APPLICABLE`：当前无必需外部服务；GitLab 仅作为可选 Build Service | manual-release §1、development.md |
| Tauri sidecar / externalBin | `NOT APPLICABLE`：`src-tauri/tauri.conf.json` 未配置 `externalBin` | `src-tauri/tauri.conf.json` |

## 4. Windows Validation Queue 与集中验证计划

本节把 [../development/cross-platform-validation.md](../development/cross-platform-validation.md) §16 的“批量开发、集中验证”落到项目内：开发期间滚动累计待验证项，进入 `Windows Validation Preparation` 时再把整个 final diff 汇总为集中验证计划。默认状态为 `WINDOWS_VERIFICATION_PENDING`；只有缺少该 Windows 验证结果会导致后续实现无法可靠继续时才标为 `WINDOWS_VERIFICATION_BLOCKING`。

### 4.1 队列字段与优先级

每个验证项至少记录：validation item、related feature / change、relevant files / modules、why Windows validation is required、exact behavior to verify、prerequisite、expected result、priority、whether it blocks further Linux development。

优先级：`P0`（必须验证，失败意味着任务不能完成）、`P1`（重要的平台兼容性验证）、`P2`（建议验证，但不阻塞主要功能）。

### 4.2 当前队列（截至 2027-01-02）

| ID | 验证项 | 状态 | 优先级 | 阻塞后续 Linux 开发 |
| --- | --- | --- | --- | --- |
| Q1 | `--preset` 非交互 CLI 行为（TUI/CLI） | `WINDOWS_PASS`（2026-12-19 实测；未知预设退出码已按 M2 对齐为 `2`） | P1 | 否 |
| Q2 | Windows Terminal 原生 TUI 交互复验 | `WINDOWS_PASS`（2026-12-21 M3-3B 复测：`win_input.rs` + `OpenClipboard` 重试修复后，`第一行 r q ?` / `中文🙂🚀é` 粘贴无误触、`Win+.` emoji 插入、默认简繁 `乌龟 → 烏龜` 与 `Tab`+`c` 复制往返均通过；历史 2026-12-19 已知 emoji 限制已消除） | P1 | 否 |
| Q3 | 发布前 Windows 资产与启动 smoke（GUI + TUI） | `WINDOWS_PASS`（本地 Release 构建、`.7z` 结构经 Bandizip `bz.exe l` 核验与基础启动/纯文本复制通过；完整 `verify_release_assets.py` 待版本同步为候选 tag 后执行） | P1 | 否 |
| Q4 | GUI 中文布局与排版（WebView2/DPI/窗口控制/剪贴板） | `WINDOWS_PASS`（默认/最小窗口、窄屏堆叠、标题栏控制、纯文本剪贴板人工确认通过） | P1 | 否 |
| Q5 | 简繁转换默认启用与 `--no-default-features` 反向构建（opencc-fmmseg 0.13.1） | `WINDOWS_PASS`（2026-12-21 M3-3A：`simplified-trad-conversion` 已默认启用，`--profile rust`、`--profile feature` 反向 `--no-default-features` + `tui` 校验、release `copypolish-tui.exe` 约 4.23 MiB 与 Windows Terminal 实测 `乌龟 → 烏龜` 均通过） | P1 | 否 |
| Q6 | Tauri 运行时与 CLI 升级（#85、#79、#91、#93、#95、CLI 2.12.2、#142 Tauri 2.13.1） | `WINDOWS_PASS`（MSVC Release/Debug 构建、WebView2 `158.0.4370.61` E2E 与人工启动通过） | P1 | 否 |
| Q7 | 发布链路 Actions 跨主版本升级（#69、#67、#65、#64） | `LINUX_VERIFIED`（发布链路已在 CI 实测） | P2 | 否 |
| Q8 | v0.7.0-pre1 发布候选资产与上传/下载链路 | `WINDOWS_VERIFICATION_PENDING`（本地 GUI/TUI `.7z` 已用 Bandizip 打包核验；待合并 `dev`、提升版本/tag 后跑 `release.yml` 演练与 `verify_release_assets.py`） | P0 | 否 |
| Q9 | E2E wdio provider 1.5.0（Rust + JS 同步升级，#98、#101） | `WINDOWS_PASS`（W2 embedded 3/3 与 W4 W3C smoke 2/2 通过） | P1 | 否 |
| Q10 | M1 GUI 差异高亮渲染、DPI 缩放、剪贴板纯文本复验与 TUI 状态栏摘要 | `WINDOWS_PASS`（2026-12-19 复测：手动模式下纯空格高亮、浅色/深色主题对比度、按钮激活态与纯文本复制均正常） | P1 | 否 |
| Q11 | M2 CLI `--check`/`--diff`/`--stats`/目录批处理/`--in-place` 路径、CRLF 与退出码原生验收 | `WINDOWS_PASS`（中文/空格路径、CRLF、`0`/`1`/`2`、`--diff`、`--stats=json`、mtime 保留与 NTFS junction 拒绝/跳过全部通过） | P1 | 否 |
| Q12 | M3-1：GUI 自定义预设保存/应用/删除与 `rules.yaml` 持久化（exe 目录与 `%APPDATA%\CopyPolish` 回退、NTFS ACL 保持）；WebView2 中文 IME 在正则模式输入框的组合输入与内联错误显示；CLI `--preset <中文名>` 在 PowerShell / cmd 下的参数编码；Windows Terminal TUI 自定义预设浮层中文名显示；WebView2 粘贴含 NUL/C0/bidi 字符的文本后格式化与纯文本复制结果 | `WINDOWS_PASS`（2026-12-21 实测：PowerShell 7 `--preset 公众号排期` + 正则 + bidi/C0 清洗自动化与 GUI/TUI 人工项均通过；TUI 帮助浮层对齐已随本轮微修） | P1 | 否 |
| Q13 | M3-2：显式全局热键（失焦/最小化单次触发、冲突降级）、系统托盘图标/DPI/Tooltip/菜单、「关闭最小化到托盘」与彻底退出无残留（进程/幽灵图标/热键释放）、非文本剪贴板零破坏、中文/多行/Emoji 回写 | `WINDOWS_PASS`（2026-12-21 人工实测：热键、托盘图标/DPI/菜单、非文本保护、中文/多行/Emoji 回写、最小化与彻底退出无残留均通过） | P1 | 否 |
| Q14 | v0.8.0 阶段 1：WebdriverIO 10.2.0 + `tauri-plugin-wdio 2.0.0` / `tauri-plugin-wdio-webdriver 2.0.0` 原生 embedded E2E 与标准 W3C smoke 回归 | `WINDOWS_PASS`（2026-12-24 自动化实测：embedded 核心 6/6、W3C smoke 2/2、`e2e` typecheck 全部通过） | P0 | 否 |
| Q15 | v0.8.0 阶段 2A：地区简繁转换（`s2twp` / `tw2sp` / `s2hk`）GUI / TUI / CLI 原生验收（含行内代码保护与 TUI `Ctrl+E` 循环） | `WINDOWS_PASS`（2026-12-24/25 CLI 实测与 M1 人工复核均通过） | P1 | 否 |
| Q16 | v0.8.0 阶段 3A / 3B / 3C：主工具栏与系统托盘预设二级菜单同步、隐藏窗口切换与彻底退出、自定义预设 JSON 导入导出与同名冲突提示、纯内存撤销栈（不劫持原生 `Ctrl+Z`）、`tauri-plugin-dialog` 原生打开/保存对话框与取消态 | `WINDOWS_PASS`（2026-12-25 M2 / M3 / M4 人工复核全部通过） | P1 | 否 |
| Q17 | v0.8.0 阶段 4A：CLI `--config`（含缺失与 NTFS junction 拒绝退出码 `2`）、`--conversion`、`--list-rules` / `--list-presets`、`--preset` 完整展开与 `--clipboard` 真实 Windows 剪贴板往返 | `WINDOWS_PASS`（2026-12-24 PowerShell 7 实测 14/14 全部通过） | P1 | 否 |
| Q18 | v0.9.0 阶段 1：独立 `copypolish.exe`（零 `desktop`/`tui` 依赖 Release 构建）CLI 参数、NTFS junction 拒绝（退出码 `2`）、`--clipboard` 真实 Windows 剪贴板往返与 `copypolish-tui.exe` 非交互输出一致性 | `WINDOWS_PASS`（2026-12-25 PowerShell 7 实测全部通过：`copypolish.exe` 3.95 MiB、NTFS junction 退出码 `2`、剪贴板往返与幂等校验、与 `copypolish-tui.exe` 输出一致） | P1 | 否 |
| Q19 | v0.9.0 阶段 2：桌面端原生文件拖放（`dragDropEnabled: true`）Embedded / W3C E2E 无回归，以及 Windows 资源管理器真实拖放人工复核（D1 悬停遮罩、D2 单文件载入与撤销、D3 多文件拒绝、D4 目录/非 UTF-8/超 2 MiB/NTFS junction 拒绝、D5 导入/导出按钮回归） | `WINDOWS_PASS`（2026-12-25 Embedded E2E 核心 6/6、W3C smoke 2/2 与 D1–D5 人工复核全部通过） | P1 | 否 |
| Q20 | v0.10.0 阶段 1–3：独立 `copypolish.exe`（`tauri-build` 可选化后零 `desktop`/`tui` Release 构建）与 `copypolish-tui.exe` 原生回归，覆盖 5 类新保护区间（TOML `+++`、Obsidian `[[...]]`/`![[...]]`、Markdown 脚注、Callout、Typst 公式与美元防误伤）、`hk2s`/`s2tw`/`tw2s` 地区变体对照、以及 Windows 反斜杠路径下 `--include`/`--exclude`/`--no-ignore`/`.gitignore`/`.copypolishignore`（含 `!pattern`）/默认 `.typ`/NTFS junction 拒绝（退出码 `2`）与两二进制输出一致性 | `WINDOWS_PASS`（2027-01-02 PowerShell 7 实测全部通过：`copypolish.exe` `4.70 MiB`、`copypolish-tui.exe` `5.02 MiB`，Phase 2 与 Phase 3 全量断言及双二进制一致性均通过） | P1 | 否 |
| Q21 | v0.10.0 阶段 0–3 桌面端与设置存储回归：WebdriverIO 10 Embedded E2E 全量 + 重启/损坏/NTFS ACL 设置专项回归 + 标准 W3C smoke（覆盖 `similar 3.3.0`、`user_settings` 拆分子模块、`useAppController` `useMemo` 修复与 `hk2s`/`s2tw`/`tw2s` 选项） | `WINDOWS_PASS`（2027-01-02 自动化实测全部通过：Embedded 核心 6/6、`restart-settings` 2/2、`corrupt-settings` 3/3、`acl-settings` 1/1、W3C smoke 2/2） | P0 | 否 |

当前无 `WINDOWS_VERIFICATION_BLOCKING` 项。Q5–Q7 于 2026-09-30 开放 PR 评估后新增，Q8 于同日 `v0.7.0-pre1` 发布准备阶段新增；Q6 的范围于 2026-10-12 评估轮扩展到 Tauri 2.12.x 升级集并于 2026-12-18（#142）覆盖 Tauri 2.13.1；Q10 与 Q11 于 2026-12-19 随 M1 / M2 阶段新增；Q14–Q17 于 2026-12-25 随 `v0.8.0` 阶段 5 集中验收新增并闭环；Q18–Q19 于 2026-12-25 随 `v0.9.0` 阶段 3 集中验收新增并闭环；Q20–Q21 于 2027-01-02 随 `v0.10.0` 阶段 4 集中验收新增并闭环；计划见 `docs/roadmap.md`。

**Q7 状态说明（2026-09-30）**：四个 Actions PR（#65、#64、#69、#67）已 squash 合并到 `dev`，组合演练 run **36689011567** 与最终基线复验 run **36693479446** 均在 GitHub Actions 上实际执行，`validate → build-linux → build-windows → windows-smoke → assemble` 全部 `success`，artifact 上传、跨平台下载与汇总链路均产出完整资产。因此发布链路的**自动化部分已取得真实执行证据**，不再依赖普通 PR CI 推断；仍保留本项以记录 Windows 资产在真实环境的人工复核。

#### Q1 — `--preset` 非交互 CLI 行为

- related change：`6e8c034 feat(cli): add --preset parameter for non-interactive mode`；
- relevant files / modules：`src-tauri/src/tui/cli.rs`、`README.md`、`docs/testing.md`；
- why Windows validation is required：TUI/CLI 以 Windows 资产 `CopyPolish-tui.exe` 发布，参数解析、stdout/stderr 与退出码属于 Windows 运行时可验证行为（`docs/testing.md` §2.2 门禁 5、§7.12）；
- exact behavior to verify：`copypolish-tui.exe --input <file> --output <file> --preset pdf-cleaning`（以及 `copywriting`、`technical-docs`）按预设启用规则；未知预设输出 `文案净排：未知预设：<key>（可选：copywriting、pdf-cleaning、technical-docs）` 并以退出码 `2` 结束（M2 已将参数/IO/运行时错误统一为 `2`，保留 `1` 给 `--check` 存在待排版改动场景）；`--preset` 与显式 `--rules` 并存时 `--rules` 优先；`--input` / `--output` 覆盖 Windows 盘符路径与 Unicode 文件名；
- prerequisite：Windows 原生 checkout，并执行 `cargo build --manifest-path src-tauri/Cargo.toml --features tui --release --bin copypolish-tui`；
- expected result：与 Linux 行为一致，无 panic、无编码问题；可按 `docs/testing.md` §7.12 的 transcript 结构留证（若需把 preset 场景加入 transcript runner，属独立开发任务）；
- 未覆盖原因：`6e8c034` 的提交时间为 2026-09-07 23:09，晚于 Runbook 2026-09-07 用户确认条目（文件写入时间 21:51），也晚于 2026-09-04 的完整 Windows 复验，因此无法确认已被覆盖。

#### Q2 — Windows Terminal 原生 TUI 交互复验

- related change：`docs/roadmap.md` P0「依赖与安全维护」条目要求（ratatui / `lru` 升级后需复验），并叠加 `6e8c034` 的 TUI/CLI 改动；
- relevant files / modules：`src-tauri/src/tui/**`、`docs/windows-e2e-runbook.md` §4；
- why Windows validation is required：raw-mode、规则面板、快捷键、Unicode 粘贴、OSC 52 与终端状态清理只能在真实 Windows Terminal + PowerShell 7 中验证；
- exact behavior to verify：按 `docs/windows-e2e-runbook.md` §4.4 的交互步骤逐项确认；
- prerequisite：Windows Terminal、PowerShell 7、当前 release binary；
- expected result：满足 Runbook §4.5 的完成判定；
- 说明：与 Q1 共用同一次 Windows 会话（先跑非交互 CLI，再进入交互复验），避免为零散功能分别安排 Windows 启动。

#### Q3 — 发布前 Windows 资产与启动 smoke

- related change：项目发布门禁（`docs/release/manual-release.md` §6.1、`docs/testing.md` §2.2 门禁 6）；
- relevant files / modules：`scripts/build_release_local.ps1`、`scripts/verify_release_assets.py`；
- why Windows validation is required：Windows 资产必须在 Windows 原生构建与验收，项目未配置交叉编译；
- exact behavior to verify：`CopyPolish.exe` 启动、一次真实格式化、设置保存与重启恢复、剪贴板、退出；`CopyPolish-tui.exe` 在 Windows Terminal 的 raw-mode / OSC 52 / 保存退出；`.7z` 根目录结构，以及 `--platform windows` / `--platform all` 与哈希校验；
- prerequisite：待发布 tag / 候选资产（当前开发基线为 `0.7.0-dev.1`，尚无候选 tag）；
- expected result：发布资产门禁全部通过；
- 触发时机：发布前（不是当前开发阶段的阻塞项）。

#### Q4 — GUI 中文布局与排版

- related change：`docs/roadmap.md` P1「GUI 中文布局与排版」；主界面重排、设置分类导航、模式文案修正、复制反馈优化；
- relevant files / modules：`frontend/src/App.tsx`、`frontend/src/index.css`、`frontend/src/components/SettingsDialog.tsx`、`frontend/src/components/HelpDialog.tsx`、`frontend/src/components/settings/*`；
- why Windows validation is required：桌面默认窗口 920×720、最小窗口 800×600、DPI 缩放、窗口拖动/最小化/最大化/关闭、真实系统剪贴板只能在 Windows 原生 WebView2 环境验证；
- exact behavior to verify：默认与最小窗口下左右对照与窄屏堆叠正常；实时/手动模式标题与立即排版动作正确；设置六个分类可切换且焦点可用；浅色/深色主题、80%–125% 界面缩放、中文与中英文混排无溢出；复制结果/复制并清空/清空输入语义保持；
- prerequisite：Windows 原生 checkout，并执行 `npm run build:app --prefix e2e` 构建当前 GUI；
- expected result：界面行为与 Linux 验证一致；出现 Computer Use 不可用时按 §4.5 标记 `BLOCKED`，进入人工队列复核。

#### Q5 — 简繁转换 feature 构建（opencc-fmmseg 0.12.x）

- related change：开放 PR #80（`opencc-fmmseg` 0.12.0 → 0.12.1）；`dev` 已由 #73 将依赖升级至 0.12.0；
- relevant files / modules：`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`、`scripts/verify.py`、简繁转换相关 Rust 模块；
- why Windows validation is required：`simplified-trad-conversion` 是可选 feature，`scripts/verify.py` 的 Rust 步骤只覆盖 default 与 `tui`，常规 CI 绿灯不覆盖该 feature；该 feature 引入 `zstd` 等 native 编译，Windows MSVC 与默认 Linux 构建的编译结果可能不同；
- exact behavior to verify：以 `--features simplified-trad-conversion` 构建 Tauri 应用与 TUI；在 GUI 中确认 capability 为 true、`t2s` / `s2t` 选项可用且输出正确；确认默认构建仍 capability 为 false 且选项禁用；
- prerequisite：Windows 原生 checkout，可用的 Rust MSVC 工具链；已执行启用该 feature 的 `cargo test`；
- expected result：feature 构建编译通过且转换输出正确；默认构建行为不变；不出现 native 链接或运行时错误；
- 备注：需先在 Linux 侧为该 feature 建立可执行的验证入口，否则本项无法在 Windows 上给出有效结论。

#### Q6 — Tauri 运行时与 CLI 升级（#85、#79、#91、#93、#95）

- related change：已合并 #85（`@tauri-apps/cli` 2.11.4 → 2.11.5）、#79（Rust `tauri` 2.11.5 → 2.11.6）；2026-10-12 评估轮新增 #91（`tauri-build` 2.6.3 → 2.7.1）、#93（Rust `tauri` 2.11.6 → 2.12.2，连带 `tauri-runtime` / `tauri-runtime-wry` 2.12.1 与 `wry` 0.55.1 → 0.57.0）、#95（`@tauri-apps/api` 2.11.1 → 2.12.1），以及本仓库提交的 `@tauri-apps/cli` 2.11.5 → 2.12.2；
- relevant files / modules：`frontend/package-lock.json`、`src-tauri/Cargo.lock`、Tauri 打包配置；
- why Windows validation is required：Tauri 打包、MSVC 构建、WebView2 宿主行为与前端单测覆盖范围不同，次要版本也可能在 Windows 侧引入差异；
- exact behavior to verify：Windows 原生 `cargo build` 与 Tauri 打包成功；应用启动、WebView2 加载、窗口控制与剪贴板行为正常；发布资产仍能正常生成；
- prerequisite：Windows 原生 checkout 与 MSVC 工具链；
- Linux 侧已取得证据（2026-10-12）：#91 / #93 的 PR CI 在 GitHub Actions 上实际执行 `--profile rust`（fmt / clippy / test，default 与 `tui`）通过；本轮恢复依赖门禁后 `--profile audit` 通过（RustSec 0 漏洞、前端与 E2E npm 审计通过、SBOM 与许可证清单一致）；
- Linux 侧未执行：`--profile feature`（当前 Linux 工作环境缺少 GTK / WebKitGTK 系统依赖，无法构建 Tauri crate），需在具备系统依赖的 Linux 环境或 Windows 侧补跑；
- expected result：构建与运行行为与升级前一致。

#### Q9 — E2E wdio provider 1.5.0（Rust + JS 同步升级）

- related change：Rust `tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` 1.4.0 → 1.5.0（#98、#101）与 JS `@wdio/tauri-service` / `@wdio/tauri-plugin` 1.3.0 → 1.5.0（`e2e`）、前端 devDependency `@wdio/tauri-plugin` 1.4.0 → 1.5.0；
- relevant files / modules：`src-tauri/Cargo.lock`、`src-tauri/Cargo.toml`（`e2e-wdio` feature）、`e2e/package.json`、`e2e/wdio.conf.ts`、`frontend/package.json`；
- why Windows validation is required：embedded WebDriver server 运行在应用进程内，Windows 侧的 WebView2 宿主、进程清理与端口/会话行为与 Linux 不同；且 `e2e-wdio` feature 不在任何 `scripts/verify.py` profile 或 GitHub CI 覆盖范围内；
- exact behavior to verify：`cargo check --features e2e-wdio` 在具备系统依赖的环境可编译；Windows 原生 embedded provider 会话建立、spec 运行与退出清理正常；标准 W3C provider 兼容性 smoke 仍通过；
- prerequisite：Windows 原生 checkout 与 MSVC 工具链；Linux 侧需具备 GTK / WebKitGTK 系统依赖才能执行 feature 编译检查；
- Linux 侧已取得证据（2026-10-12）：`npm ci --prefix e2e`、`npm run typecheck --prefix e2e`（`wdio.conf.ts` 的 `driverProvider` / `embeddedPort` 选项在 1.5.0 typings 下通过）、关键包动态导入与 `--profile audit` 均通过；
- Linux 侧未执行：`cargo check --features e2e-wdio`、E2E embedded / W3C provider 回归（当前工作环境缺少 GTK / WebKitGTK 系统依赖）；
- expected result：provider 行为与升级前一致，无会话建立失败或进程残留。

#### Q7 — 发布链路 Actions 跨主版本升级（#69、#67、#65、#64）

- related change：开放 PR #69（upload-artifact 4.6.2 → 7.0.1）、#67（download-artifact 4.3.0 → 8.0.1）、#65（checkout 4.4.0 → 7.0.1）、#64（setup-node 4.4.0 → 7.0.0）；
- relevant files / modules：`.github/workflows/ci.yml`、`.github/workflows/release.yml`；
- why Windows validation is required：这四个 PR 修改发布工作流，普通 PR CI 只覆盖 `ci.yml`，不执行 `release.yml` 的资产上传、跨平台下载与汇总；跨主版本升级的 artifact 行为差异只能在真实发布流程中暴露；
- exact behavior to verify：Linux 与 Windows 资产分别上传成功；Windows smoke 步骤能下载对应资产；汇总步骤能取得完整发布 artifact 且哈希校验通过；
- prerequisite：候选 tag 与发布流程执行权限；
- expected result：上传、下载、汇总链路全部成功，资产完整；
- 备注：这四个 PR 当前 CI 的 Rust 失败由既有 `cli.rs` rustfmt 问题引起（已由 #77 在 `dev` 修复），**不能据此判断 Actions 升级本身有问题**；需更新基线并重跑 CI 后再评估，且必须验证 `release.yml` 实际执行。

#### Q10 — M1 GUI 差异高亮渲染、DPI 缩放、剪贴板纯文本复验与 TUI 状态栏摘要

- related change：M1 不可见字符/NBSP 清洗、按规则命中统计与差异高亮（`docs/roadmap.md` M1-A / M1-B）；
- relevant files / modules：`frontend/src/components/OutputDiffView.tsx`、`frontend/src/components/RuleHitSummary.tsx`、`frontend/src/hooks/useDiffHighlightPreference.ts`、`frontend/src/App.tsx`、`src-tauri/src/tui/ui.rs`；
- why Windows validation is required：WebView2 中 `<mark>` / `<del>` 高亮渲染与深浅色主题对比度、80%–125% DPI 缩放下结果区头部开关与命中摘要布局、真实系统剪贴板在开启高亮时复制/复制并清空仍为纯文本（不含标记字符）、以及 Windows Terminal 状态栏命中摘要宽度截断均只能在 Windows 原生环境验收；
- exact behavior to verify：开启/关闭「高亮差异」开关并在浅色/深色主题与 80%–125% DPI 下核对 `<mark>` / `<del>` 视觉与对比度；展开命中摘要确认中文规则名与计数显示正常；开启高亮后点击「复制结果」与「复制并清空」，在记事本粘贴确认纯文本不含任何高亮标记；在 Windows Terminal 启动 TUI 核对状态栏命中摘要不撑破窄屏；
- prerequisite：Windows 原生 checkout，执行 `npm run build:app --prefix e2e` 与 `cargo build --manifest-path src-tauri/Cargo.toml --features tui --release --bin copypolish-tui`；
- expected result：高亮与摘要渲染清晰无溢出，复制内容为纯文本，`localStorage` 偏好刷新后保留且不写入 `rules.yaml`，TUI 状态栏清晰可读；可与 Q4 / Q2 合并在同一次集中验证窗口执行。

#### Q11 — M2 CLI 校验、差异、统计与目录批处理原生验收

- related change：M2 CLI 校验与批处理（`docs/roadmap.md` M2）；
- relevant files / modules：`src-tauri/src/tui/cli/mod.rs`、`src-tauri/src/tui/cli/io_batch.rs`、`src-tauri/src/tui/cli/report.rs`、`src-tauri/src/engine/outcome.rs`、`src-tauri/tests/cli_batch.rs`；
- why Windows validation is required：Windows 盘符路径、含中文与空格路径、PowerShell 7 控制台编码与 `$LASTEXITCODE`（`0`/`1`/`2`）、CRLF 文件就地原子写回、NTFS 符号链接与 directory junction（reparse point）拒绝行为均需在真实 Windows 环境验收；
- exact behavior to verify：在 PowerShell 7 下对含中文/空格路径与 CRLF 文档执行 `copypolish-tui.exe --check`（核对 `$LASTEXITCODE` 为 `0`/`1`/`2`）、`--check --diff`、`--check --stats=json`（验证 stdout 为合法 UTF-8 JSON 可被 `ConvertFrom-Json` 解析）、目录递归 `--in-place`（验证 CRLF 保留与无改动文件 `LastWriteTime` 不变），以及对 NTFS junction 执行 `--in-place` 被拒绝（退出码 `2`）且目录遍历跳过 junction；
- prerequisite：Windows 原生 checkout，执行 `cargo build --manifest-path src-tauri/Cargo.toml --features tui --release --bin copypolish-tui`；
- expected result：路径、编码、CRLF、原子写入、junction 拒绝与退出码全部符合设计契约；可与 Q1 / Q2 在同一次 Windows Terminal 会话中合并验收。

#### Q13 — M3-2 显式全局热键与系统托盘剪贴板排版原生验收

- related change：M3-2 显式全局热键与系统托盘剪贴板排版（`docs/roadmap.md` M3-2）；
- relevant files / modules：`src-tauri/src/desktop/`、`src-tauri/src/user_settings/desktop.rs`、`frontend/src/components/settings/GlobalHotkeySection.tsx`、`frontend/src/components/settings/TraySection.tsx`、`frontend/src/hooks/useClipboardFormatToast.ts`；
- why Windows validation is required：Win32 `RegisterHotKey` 全局热键与冲突降级、系统托盘 DPI 与 Tooltip 刷新、无边框窗口 `CloseRequested` 最小化到托盘、彻底退出后任务管理器无残留进程 / 任务栏无幽灵托盘图标 / 热键释放、以及真实 Windows 剪贴板非文本（图片/文件）零破坏均只能在 Windows 原生桌面验收；
- exact behavior to verify：
  1. 开启全局热键后，在主窗口失焦或最小化状态下于记事本/浏览器中按下组合键，验证单次触发排版；测试与系统/其他应用冲突时的降级提示不崩溃；
  2. 托盘图标正常显示（DPI 清晰）、悬停 Tooltip 随排版结果更新、左键唤醒主窗口、右键菜单「显示 / 隐藏主窗口」「立即排版剪贴板」「退出文案净排」均正常；
  3. `close_to_tray=false` 时点关闭直接退出；`close_to_tray=true` 时点关闭隐藏至托盘，点托盘「退出文案净排」后任务管理器确认无残留 `CopyPolish.exe`、任务栏无幽灵托盘图标、全局热键已释放；
  4. 截图/复制图片或文件后触发热键或托盘菜单，确认跳过且原图片/文件仍可正常粘贴；
  5. 复制含中英混排、CRLF 多行与 Emoji 的纯文本，验证排版后准确回写且粘贴无乱码；对已规范文本再次触发确认不重复覆盖。
- prerequisite：Windows 原生 checkout，构建桌面版应用（`npm run build:app --prefix e2e` 或 `npm run tauri:build`）；
- expected result：全局热键、托盘生命周期、非文本保护与纯文本回写全部符合安全契约，无崩溃与资源残留。

#### Q14 — v0.8.0 WebdriverIO 10 + `tauri-plugin-wdio 2.0.0` E2E 回归

- related change：v0.8.0 阶段 1 依赖债清零（PR #185）；
- relevant files / modules：`src-tauri/Cargo.toml`、`e2e/package.json`、`e2e/wdio.conf.ts`、`e2e/wdio.webdriver.conf.ts`、`frontend/package.json`；
- why Windows validation is required：WebdriverIO 10 与 `tauri-plugin-wdio 2.0.0` / `tauri-plugin-wdio-webdriver 2.0.0` 在 Windows WebView2 下的会话建立、embedded IPC 与 W3C WebDriver 通信只能在 Windows 原生环境验证；
- exact behavior to verify：执行 `npm run build:app --prefix e2e && npm run test --prefix e2e` 与 `npm run build:app:webdriver --prefix e2e && npm run test:webdriver --prefix e2e`，核对真实用例通过计数（严禁 `finished=0`）；
- prerequisite：Windows 原生 checkout，WebView2 Evergreen Runtime 可用；
- expected result：embedded 核心 spec（6/6）与 W3C smoke（2/2）全部通过，退出后无残留进程。

#### Q15 — v0.8.0 地区简繁转换（`s2twp` / `tw2sp` / `s2hk`）原生验收

- related change：v0.8.0 阶段 2A 地区简繁转换扩展（PR #186）；
- relevant files / modules：`src-tauri/src/engine/model.rs`、`src-tauri/src/engine/pipeline.rs`、`src-tauri/src/tui/`、`frontend/src/components/settings/`；
- why Windows validation is required：验证默认构建的 `opencc-fmmseg 0.13.3` 在 Windows GUI/TUI/CLI 下的真实地区词输出、行内代码受保护区间与 Windows Terminal `Ctrl+E` 循环；
- exact behavior to verify：GUI 设置「替换与转换」依次切换 `s2twp` / `tw2sp` / `s2hk` 核对 `使用软件在LeanCloud上` 实时输出及行内代码保护；CLI `--conversion` 覆盖三种模式；
- prerequisite：启用 `custom-protocol` 的桌面二进制与 release `copypolish-tui.exe`；
- expected result：三种地区词模式输出准确、保护区间不被误转。

#### Q16 — v0.8.0 桌面 GUI、托盘预设同步、预设 JSON 导入导出、内存撤销栈与原生文件对话框验收

- related change：v0.8.0 阶段 3A / 3B / 3C（PR #188、#189、#190）；
- relevant files / modules：`src-tauri/src/desktop/tray.rs`、`src-tauri/src/desktop/mod.rs`、`src-tauri/src/user_settings/presets.rs`、`src-tauri/src/file_io.rs`、`frontend/src/hooks/useInputHistory.ts`、`frontend/src/components/settings/UserPresetsSection.tsx`、`frontend/src/lib/tauri/`；
- why Windows validation is required：Tauri 2 `SubmenuBuilder` + `CheckMenuItem` 在 Windows 任务栏托盘下的勾选刷新、隐藏窗口状态同步、彻底退出无残留，以及 `tauri-plugin-dialog` Windows 原生打开/保存对话框与取消态只能在 Windows 原生桌面验收；
- exact behavior to verify：主工具栏与托盘「排版预设」二级菜单双向同步（含隐藏窗口后切换与彻底退出）；自定义预设 JSON 复制导出、粘贴导入与同名冲突提示；清空/导入前压入纯内存撤销栈且不劫持原生 `Ctrl+Z`；原生打开/保存对话框取消态安静不报错、读写 UTF-8 内容一致；
- prerequisite：启用 `custom-protocol` 的桌面二进制 + 隔离临时 `COPYPOLISH_E2E_SETTINGS_DIR`；
- expected result：M2、M3、M4 人工核查项全部通过，无报错、无残留进程或幽灵图标。

#### Q17 — v0.8.0 CLI 参数对等与真实 Windows 剪贴板往返验收

- related change：v0.8.0 阶段 4A CLI 能力对等补齐（PR #191）；
- relevant files / modules：`src-tauri/src/tui/cli/`、`src-tauri/src/user_settings/storage.rs`；
- why Windows validation is required：验证 PowerShell 7 下 `--config` 路径加载、NTFS junction 拒绝（退出码 `2`）、`--list-rules=json` / `--list-presets=json` 编码、以及 `--clipboard` 通过 Win32 `arboard` 与真实 Windows 剪贴板的只读检查和写回幂等性；
- exact behavior to verify：执行 `--help`、`--list-rules=json`、`--list-presets=json --config`、`--config`（有效/缺失/NTFS junction）、`--preset` 覆盖、`--conversion s2twp/tw2sp/s2hk`、`--clipboard --check`（不改写，退出码 `1`）与 `--clipboard` 写回及二次幂等运行；
- prerequisite：release `copypolish-tui.exe`；
- expected result：14 项原生 CLI 与剪贴板用例全部通过，原剪贴板可无损还原。

#### Q18 — v0.9.0 独立 `copypolish.exe` 纯 CLI 原生验收

- related change：v0.9.0 阶段 1 纯 CLI 轻量二进制解耦（PR #199，方案 B-lite）；
- relevant files / modules：`src-tauri/Cargo.toml`、`src-tauri/build.rs`、`src-tauri/src/bin/copypolish.rs`、`src-tauri/src/cli/`、`src-tauri/src/shared_config.rs`、`src-tauri/src/clipboard.rs`；
- why Windows validation is required：验证无 `desktop` / `tui` 依赖的独立 `copypolish.exe` 在 Windows MSVC 下的构建体积、无参帮助、NTFS junction 拒绝、真实 Windows 剪贴板 `--clipboard` 读写往返，以及与 `copypolish-tui.exe` 非交互输出 100% 一致；
- exact behavior to verify：以 `--no-default-features --features simplified-trad-conversion --release --bin copypolish` 构建并执行无参帮助、`--list-rules=json` / `--list-presets=json`、`--config` + `--conversion`（`s2twp`/`tw2sp`/`s2hk`）、NTFS junction 拒绝（`--config` 与 `--in-place` 均退出码 `2`）、`--clipboard --check` / 写回 / 幂等复跑并还原原剪贴板，以及与 `copypolish-tui.exe` 同输入对比；
- prerequisite：Windows 原生 checkout 与 MSVC 工具链；
- expected result：零 `desktop`/`tui` 依赖编译成功（`3.95 MiB`），全部原生 CLI / 剪贴板 / junction 用例通过且与 `copypolish-tui.exe` 输出一致。

#### Q19 — v0.9.0 桌面端原生文件拖放与异常文件拦截验收

- related change：v0.9.0 阶段 2 桌面端窗口文件拖拽载入（PR #200）；
- relevant files / modules：`src-tauri/tauri.conf.json`、`src-tauri/src/desktop/drag_drop.rs`、`src-tauri/src/desktop/mod.rs`、`src-tauri/src/file_io.rs`、`frontend/src/lib/tauri/files.ts`、`frontend/src/hooks/useFileTransfer.ts`、`frontend/src/App.tsx`；
- why Windows validation is required：Tauri `dragDropEnabled: true` 与 Windows WebView2 原生 `WindowEvent::DragDrop` 事件、资源管理器多文件/目录/NTFS junction 拖放拦截及 E2E 回归只能在 Windows 原生桌面环境验证；
- exact behavior to verify：执行 Embedded E2E 与 W3C smoke 确认开启 `dragDropEnabled: true` 无回归；启动启用 `custom-protocol` 的 Release 桌面二进制逐项完成 D1（浅/深色悬停高亮遮罩）、D2（单文件拖入排版、仅提示基名、撤销恢复）、D3（多文件拒绝并保留原输入）、D4（目录/非 UTF-8/超 2 MiB/NTFS junction 拒绝并保留原输入）、D5（导入/导出文件按钮与取消态回归）；
- prerequisite：Windows 原生 checkout、WebView2 Evergreen Runtime、启用 `custom-protocol` 的 Release 桌面二进制与隔离临时目录；
- expected result：Embedded / W3C E2E 与 D1–D5 人工复核全部通过，无残留进程或临时文件。

### 4.3 集中验证计划（Windows Validation Preparation 输出）

本轮（2026-09-15）变更影响评估：final diff 只包含文档（`AGENTS.md`、`docs/**`、`docs/validation/**`），没有应用代码、构建配置或依赖变化。

| 类别 | 本轮验证项 | 说明 |
| --- | --- | --- |
| Build / Toolchain | 无新增 | 未改动 `src-tauri/Cargo.toml`、`package.json`、工具链或 CI 配置 |
| Runtime | Q1（`--preset` CLI）、Q3（启动 smoke） | Q1 来自 `6e8c034`；Q3 属发布前置门禁 |
| Filesystem | Q1 的输入 / 输出路径行为 | 覆盖 Windows 盘符路径与 Unicode 文件名 |
| Integration | 无新增 | 本轮无 IPC / 外部服务变更 |
| Packaging | Q3 | 便携版 `CopyPolish-windows-x64.7z` 与 `CopyPolish-tui-windows-x64.7z` |
| Regression | Q2（Windows Terminal 交互）；W2–W4（GUI E2E 门禁）本轮不触发 | GUI E2E 仅在应用代码变更时复跑，本轮为纯文档改动 |

合并说明：Q1 与 Q2 合并为同一次 Windows Terminal 会话；未为单个功能分别安排 Windows 启动。

Handoff 字段模板（每个测试项）：ID、test name、purpose、related changes、prerequisites、steps / command、expected result、priority、是否需要人工交互。

### 4.4 不需要 Windows 验证的项（判定记录）

| 项 | 判定 | 依据 |
| --- | --- | --- |
| `scripts/evaluate_corpus.py` 语料评测框架（`d4d20dc`） | `NOT_APPLICABLE` | 开发期本地 Python 工具，不随应用或 TUI 资产发布；规范见 `docs/source-corpus-spec.md`、`docs/roadmap.md` |
| 本轮文档改动（`AGENTS.md`、`docs/**`） | `NOT_APPLICABLE` | 纯文档，无平台运行时行为；Linux 侧由 `python3 scripts/verify.py --profile checks` 覆盖 |

### 4.5 Computer Use 不可用时的处理

Computer Use / GUI automation 不可用导致的无法执行**不是功能失败**：标记 `BLOCKED` 并记录 `Blocker: COMPUTER_USE_UNAVAILABLE`，不得记为 `FAIL` / `PASS` / `NOT_APPLICABLE`。处理规则见 [../development/cross-platform-validation.md](../development/cross-platform-validation.md) §17。要点：

- 疑似偶发故障允许**重试一次**，仍不可用即 `BLOCKED`，不长时间重复同一操作；
- 出现 `BLOCKED` 后重新检查依赖关系，继续执行不依赖 GUI automation 的项（build、`cargo test`、CLI、filesystem、配置、日志、进程/端口检查等）；
- 原目标可由可靠的非 GUI 方法等价验证时才可记为 `PASS`，否则保留 `BLOCKED` 并进入 §4.6；
- 不得因为一个 GUI 测试被阻塞就中止整个 Windows validation phase。

### 4.6 Manual Windows Validation Queue

在 Windows 自动验证结束后生成，收纳因 Computer Use unavailable、GUI-only workflow、required manual interaction 或不可用自动化能力而未完成的项。字段结构见 [../development/cross-platform-validation.md](../development/cross-platform-validation.md) §17.6。

| Test ID | Test name | Current status | Blocker | 来源队列项 |
| --- | --- | --- | --- | --- |
| `WIN-MANUAL-001` | Windows Terminal TUI 交互复验 | `PASS`（2026-12-21 M3-3B 复测：`第一行 r q ?` / `中文🙂🚀é` 粘贴、`Win+.` emoji 插入、默认简繁 `乌龟 → 烏龜` 与 `Tab`+`c` 复制往返全部通过；TUI 正式脱离 Beta） | 无 | Q2 |
| `WIN-MANUAL-002` | 发布版 GUI 启动与剪贴板 smoke | `PASS`（2026-12-19 人工快测：启动、排版与纯文本剪贴板通过） | 无 | Q3 |
| `WIN-MANUAL-003` | 真实 PDF/CAJ 来源文本人工验收（按需，**Deferred**） | `BLOCKED`（Deferred；待人工执行，用户反馈前不得记为 `PASS`） | `MANUAL_INTERACTION_REQUIRED` + 前置条件缺失（尚无许可或脱敏语料；2026-12-19 推迟） | 按需验收 |
| `WIN-MANUAL-004` | GUI 中文布局与排版人工复核 | `PASS`（2026-12-19 人工快测：默认/最小窗口、窄屏堆叠、标题栏控制与纯文本粘贴正常） | 无（Q10 高亮差异视觉另行跟踪） | Q4 |

#### WIN-MANUAL-001 — Windows Terminal TUI 交互复验

- **Purpose**：证明 Windows 原生 Windows Terminal + PowerShell 7 下的交互行为（raw-mode、规则面板、快捷键、Unicode grapheme、bracketed paste、复制 / OSC 52、保存与重启恢复、终端状态清理）在当前 binary 上成立。
- **Related change**：Q2（`docs/roadmap.md` P0「依赖与安全维护」条目；`6e8c034` 的 TUI/CLI 改动）。
- **Preconditions**：Windows 原生 checkout 已同步至待验证 revision；Windows Terminal 与 PowerShell 7 可用；已构建 `src-tauri\target\release\copypolish-tui.exe`；使用独立临时设置目录，不污染真实用户设置。
- **Manual test steps**：
  1. 在 PowerShell 7 中构建：`cargo build --manifest-path src-tauri/Cargo.toml --features tui --release --bin copypolish-tui`；
  2. 建立临时设置目录：`$settingsDir = Join-Path $env:TEMP ("copypolish-tui-" + [guid]::NewGuid()); New-Item -ItemType Directory -Path $settingsDir | Out-Null; $env:COPYPOLISH_E2E_SETTINGS_DIR = $settingsDir`；
  3. 在 **Windows Terminal**（不是 conhost）中启动：`& .\src-tauri\target\release\copypolish-tui.exe`；
  4. 在输入区逐个输入裸 `r`、`q`、`?`，确认字符进入正文，而不是误触规则、退出或帮助；
  5. 用方向键、Home、End、Delete 在 ASCII、中文、emoji 与多行文本上移动和编辑，重点确认最后一个 grapheme 的 Right/Delete 边界；
  6. `Ctrl+R` 打开规则面板，确认默认启用规则在默认关闭规则之前且同组顺序稳定；用 Space、`a`、`d`、`n` 切换，Esc 返回正文；
  7. `Ctrl+?` 打开帮助并核对说明；`Ctrl+Q` 退出，确认终端恢复普通输入；
  8. 执行 `Set-Clipboard -Value "第一行 r q ?`n第二行 中文🙂é"`，在 TUI 中粘贴，确认文本完整插入、换行正确、未误触快捷键；
  9. 在输出区/规则区导航并复制，用 `Get-Clipboard` 检查结果，记录 OSC 52 成功或被拦截时的状态栏提示；
  10. `Ctrl+S` 保存规则与最近输入，检查设置目录中的 `rules.yaml`、备份与 metadata；用同一目录重启，确认规则与最近输入恢复；
  11. 检查无残留进程、无监听端口、终端模式已恢复、无未预期控制序列。
- **Expected result**：所有步骤符合 `docs/windows-e2e-runbook.md` §4.4 与 §4.5 的预期；emoji 与组合字符不出现半个代理字符、占位错位或残片；OSC 52 不可用时应用给出使用 `--stdin/--output` 的提示。
- **Failure evidence to collect**：截图、输入按键序列、`stdout.txt` / `stderr.txt`、`rules.yaml` 前后副本、Windows Event Viewer 条目（如崩溃）、复现步骤。
- **Result**：`PASS` / `FAIL` / `BLOCKED`；**Notes**：___；**Error**：___；**Evidence**：___。

#### WIN-MANUAL-002 — 发布版 GUI 启动与剪贴板 smoke

- **Purpose**：证明发布资产在 Windows 原生可启动，并完成真实格式化、设置保存与重启恢复、剪贴板和退出检查。
- **Related change**：Q3（`docs/release/manual-release.md` §6.1、`docs/testing.md` §2.2 门禁 6）。
- **Preconditions**：存在发布候选 tag 与资产（`CopyPolish.exe`、`CopyPolish-windows-x64.7z`）；WebView2 Evergreen Runtime 可用（Windows 10/11 通常内置）；准备一个可写目录，或接受设置回退到 `%APPDATA%\CopyPolish`。
- **Manual test steps**：
  1. 将 `CopyPolish-windows-x64.7z` 解压到空目录，确认压缩包根目录直接包含 `CopyPolish.exe`；
  2. 双击 `CopyPolish.exe`（或在 PowerShell 中执行 `.\CopyPolish.exe`）；
  3. 等待主窗口出现，确认无 crash、无空白页；
  4. 在输入区粘贴 `在LeanCloud上，花了5000元`，确认输出按规则完成排版；
  5. 点击复制结果，在记事本中粘贴，确认内容与输出一致；
  6. 打开设置窗口，修改一项（主题或某个规则开关）并保存；
  7. 完全退出应用后重新启动，确认设置恢复为保存前状态；
  8. 检查程序目录：目录可写时应出现 `rules.yaml`；不可写时应回退到 `%APPDATA%\CopyPolish` 并在界面提示；
  9. 确认程序目录未混入测试 fixture、`node_modules`、日志或 E2E artifact。
- **Expected result**：启动正常、格式化与复制正确、设置保存与重启恢复正确、退出干净、程序目录无多余文件。
- **Failure evidence to collect**：截图、精确错误文本、`rules.yaml` 或 `%APPDATA%\CopyPolish` 内容、Windows Event Viewer 条目、复现步骤。
- **Result**：`PASS` / `FAIL` / `BLOCKED`；**Notes**：___；**Error**：___；**Evidence**：___。

#### WIN-MANUAL-003 — 真实 PDF/CAJ 来源文本人工验收（按需）

- **Purpose**：为 `cleanup.cjk-internal-space` 建立真实来源证据，并评估未来段内软换行规则。
- **Related change**：`docs/roadmap.md` 中 PDF/CAJ Spike 未完成项、`docs/acceptance/pdf-caj/`。
- **Preconditions**：取得许可或完成脱敏的真实 PDF/CAJ 文本；原件保存在 Windows 本地受控目录（建议 `E:\CopyPolish-private\pdf-caj\`）；准备好 `manifest.yaml` 与 `annotation-template.md`。
- **Manual test steps**：按 `docs/acceptance/pdf-caj/README.md` 的「操作步骤」1–6 执行：保存原件并记录许可 / hash / 来源类型 / 是否多栏 / 提取工具与日期 → 用 PDF 阅读器或 CAJViewer 复制文本（不让 CopyPolish 读取原件本体）→ 脱敏后保存为本地 `.txt` 并建立 manifest 记录 → 人工标注每个候选行边界为 `merge` / `keep` / `unknown`，并标注 CJK 空格应删除或保留及理由 → 在 E 盘 Windows checkout 通过 GUI/TUI/CLI 输入脱敏文本，记录规则关闭与开启的输出、差异、幂等性、换行风格和误删 / 漏删 → 只把脱敏后的最小片段与标注摘要加入评审包。
- **Expected result**：满足 `docs/acceptance/pdf-caj/README.md` 的验收门槛（每条样本有许可 / 脱敏说明与 hash；三类边界均覆盖；保护 Markdown、代码、URL、LaTeX、HTML、表格、公式与多栏顺序；报告 precision / recall、误删率、漏合并率与无法判断比例；输出幂等并保留 LF/CRLF）。
- **Failure evidence to collect**：脱敏后的输入 / 输出摘要、误删或漏改清单、规则开关差异、日志路径；原件、截图与临时 artifact 不入库。
- **Result**：`PASS` / `FAIL` / `BLOCKED`；**Notes**：___；**Error**：___；**Evidence**：___。

#### WIN-MANUAL-004 — GUI 中文布局与排版人工复核

- **Purpose**：证明本次中文重新布局在 Windows 原生 WebView2 下可用：默认/最小窗口布局、实时/手动模式、设置分类、主题/缩放、窗口控制与真实剪贴板。
- **Related change**：Q4（`docs/roadmap.md` P1「GUI 中文布局与排版」）。
- **Preconditions**：Windows 原生 checkout 已同步至待验证 revision；WebView2 Evergreen Runtime 可用；已执行 `npm run build:app --prefix e2e` 构建当前 GUI。
- **Manual test steps**：
  1. 启动 `CopyPolish.exe`，分别在默认窗口 920×720 与最小窗口 800×600 下确认主界面为左右对照可用布局；
  2. 缩小窗口或使用窄屏，确认输入/输出按自动布局上下堆叠且无内容被遮挡；
  3. 输入 `在LeanCloud上，花了5000元`，确认实时模式自动排版，切换手动模式后不再自动刷新并出现“立即排版”动作；
  4. 打开设置窗口，逐个切换六个分类（排版规则、替换与转换、编辑与输出、外观显示、快捷键、隐私与存储），确认内容可达且键盘焦点可见；
  5. 切换浅色/深色主题与 80%–125% 界面缩放，确认中文说明换行自然、按钮标签不拆行、长路径仍可悬停/复制；
  6. 用顶部标题栏拖动窗口，依次使用最小化、最大化/还原、关闭按钮，确认行为正常；
  7. 点击复制结果后在记事本粘贴，确认内容一致；再验证复制并清空与清空输入的原有语义保持。
- **Expected result**：布局、模式、设置、主题/缩放、窗口控制与复制语义均符合预期；中文无溢出、无遮挡、无重复反馈文案。
- **Failure evidence to collect**：截图、精确错误文本、窗口尺寸/DPI 设置、`rules.yaml` 相关内容（如涉及）、Windows Event Viewer 条目、复现步骤。
- **Result**：`PASS` / `FAIL` / `BLOCKED`；**Notes**：___；**Error**：___；**Evidence**：___。

### 4.7 阶段结束汇总（四组）

Windows 验证阶段结束时按以下四组汇报，Manual validation required 不得只给名称：

| 组 | 含义 | 当前（截至 2026-12-25，基线 `51f524a` v0.9.0 集中 Windows 原生验收） |
| --- | --- | --- |
| Automated PASS | 自动完成并通过的测试 | `W1`（`frontend`/`e2e` `npm ci` + `build` + `typecheck`）、`W2 / W3 / A2 / Q19`（Embedded E2E 核心 6/6，确认 `dragDropEnabled: true` 无回归）、`W4 / Q19`（W3C smoke 2/2）、`Q18`（独立 `copypolish.exe` 3.95 MiB 零 Tauri/TUI Release 构建 + 无参帮助/`--list-*`/`--config`/`--conversion`/NTFS junction 退出码 `2`/`--clipboard` 真实剪贴板往返 + `copypolish-tui.exe` 一致性） |
| Automated FAIL | 实际执行但发现项目问题 | 无 |
| `BLOCKED` | 因环境或前置条件无法得出结论 | `W8` `verify_release_assets.py`（待 `release/v0-9-0` 合入与 `dev -> master` 推广后执行 `release.yml` `publish=false` 演练验证 11 项资产）；`WIN-MANUAL-003`（Deferred） |
| Manual validation required / Manual findings | 人工测试结果与待跟进项 | `D1`（浅/深色拖放悬停遮罩）、`D2`（单文件拖入排版、基名提示与撤销恢复）、`D3`（多文件拒绝并保留原输入）、`D4`（目录/非 UTF-8/超 2 MiB/NTFS junction 拒绝并保留原输入）、`D5`（导入/导出文件按钮与取消态回归）：全部 `PASS` |

在用户实际执行人工测试并反馈结果前，Manual validation required 项目不得标记为 `PASS`。

## 5. 验证记录

每次 Windows 验证在本文追加一个小节，格式固定为 Validation Environment / Validation Results / Errors / Not Executed / Blocked。

### 5.1 2026-09-15 — 流程与记录文档落地（未执行 Windows 验证）

本轮任务是把 Windows 平台验证工作流写入 `AGENTS.md` 与本文，未在 Windows 环境执行任何验证；以下状态是如实记录，不代表验证通过。

#### Validation Environment

| 项 | 值 |
| --- | --- |
| 验证日期 | 2026-09-15（未执行验证，仅落地流程与记录结构） |
| Windows version | `unknown`：本轮未进入 Windows 环境，未采集 |
| Architecture | `unknown`：同上 |
| Runtime / toolchain 版本 | `unknown`：同上（项目要求见 testing.md §7.0-1） |
| Linux source branch | `dev` |
| Linux source commit | `d4d20dc0e63cd222311100591c68c9b1fde49a4f`（2026-09-07） |
| 是否包含未提交修改 | 是（working tree 含 `docs/README.md`、`docs/testing.md`、`docs/roadmap.md`、`docs/source-corpus-spec.md`、`docs/decisions/pdf-soft-wrap-spike.md`、`docs/acceptance/pdf-caj/*`，以及本次新增的 `AGENTS.md`、`docs/development/cross-platform-validation.md`、`docs/validation/windows.md`） |
| Windows 工作副本位置 | `E:\Shiraishi\VSCode Workspace\chinese_copywriting_formatter` |
| Windows 工作副本状态 | `dev` 分支 checkout，HEAD `ac92636`；存在大量本地未提交改动；本轮未同步 |
| 本轮 artifact / 日志路径 | 无（未执行） |

#### Validation Results

| ID | 验证项目 | 状态 | 执行命令 | 简要结果 |
| --- | --- | --- | --- | --- |
| W1 | 依赖安装与 E2E 类型检查 | `NOT RUN` | — | 本轮任务范围为文档落地，未在 Windows 安装依赖 |
| W2 | 默认 embedded GUI 完整回归 | `NOT RUN` | — | 同上 |
| W3 | 简繁 feature GUI | `NOT RUN` | — | 同上 |
| W4 | 标准 W3C provider smoke | `NOT RUN` | — | 同上 |
| W5 | Windows MSVC Rust/TUI 测试 | `NOT RUN` | — | 同上 |
| W6 | 设置故障、ACL、artifact 与 transcript | `NOT RUN` | — | 同上 |
| W7 | 发布资产启动 smoke | `NOT RUN` | — | 本轮无待发布资产 |
| W8 | 发布资产校验 | `NOT RUN` | — | 本轮无待发布资产 |

#### Errors

本轮无新增错误（未执行验证）。历史失败记录不在此重复，见 §5.2。

#### Not Executed / Blocked

| 项目 | 原因类别 | 说明 |
| --- | --- | --- |
| W1–W6 | 任务范围 | 本轮请求是“把验证规则写入文档”，未要求也未触发新一轮 Windows 验证；执行它们需要进入 Windows 原生会话 |
| W7–W8 | 前置条件缺失 | 没有待发布的 tag / 候选资产（insufficient environment capability / no release candidate） |
| 同步动作本身 | 任务范围 | 本轮未执行 Linux → Windows 同步；目标目录当前含大量本地未提交改动，直接同步会覆盖人工状态，必须先在 Windows 侧确认后再按 `AGENTS.md` §5.7 执行 |

### 5.2 既往 Windows 证据（非本轮结果，供追溯）

以下记录产生于本流程落地之前，保留原始描述与来源，不套用 §2 状态标记，也不能替代新一轮验证：

| 时间 | 内容 | 来源 |
| --- | --- | --- |
| 2026-09-07 | 用户确认当前维护版本的 Windows 平台验证完成，覆盖默认 embedded、简繁 feature、W3C smoke、设置恢复/损坏/ACL/reparse point、MSVC/TUI、Windows Terminal 交互和发布前 Windows smoke。未提供机器版本、命令计数或 artifact 路径，因此只作为**用户确认**记录，不构成可复现证据。 | windows-e2e-runbook.md §1.1 / §1.2、testing.md §2.2 |
| 2026-09-06 | v0.6.2 S2-B 设置存储加固（reparse point/junction 拒绝、跨进程并发保存、唯一临时文件与失败清理）由用户在 Windows 原生环境手动验证通过；同样只有用户确认，无 artifact 路径。 | windows-e2e-runbook.md §1.2.2 |
| 2026-09-04 | 最近一次带命令计数与 artifact 描述的 Windows 原生复验：前端 101/101、E2E typecheck 通过、默认 embedded 3/3、简繁 feature 2/2（s2t/t2s）、W3C smoke 2/2、Windows MSVC `cargo test --features tui` 182+5+3、损坏设置 3/3、NTFS ACL 1/1、GUI 视觉 artifact 1/1、设置快捷键控制台 1/1、TUI transcript 4/4；GUI DPI 自动矩阵与 GitLab Windows stage 跳过。 | windows-e2e-runbook.md §13 / §14、archive/validation/windows-2026-09.md |
| 2026-09-04 | 历史失败与闭环：`restart-settings.spec.ts:53` 旧 selector 强制等待 `t2s` 导致失败，spec 已按 `simplifiedTradConversion` capability 分支修正，默认与 feature 的 write/read 各 2/2；W3C smoke 首次瞬时失败未能复现，单独重跑 2/2 通过。 | windows-e2e-runbook.md §13 / §14 |

### 5.3 2026-12-19 — 集中 Windows 原生验收（`origin/dev` `b189f30` + E2E 断言修复）

本轮在主工作区之外的独立 `git worktree` 中完成自动化门禁、E2E 回归、CLI 实测、Bandizip `.7z` 打包核验与用户人工快测；不推送 `master`，不创建 tag / Release。

#### Validation Environment

| 项 | 值 |
| --- | --- |
| 验证日期 | 2026-12-19 |
| Windows version | Windows 10 Pro for Workstations（DisplayVersion `Dev`，CurrentBuild `29716`，UBR `1013`） |
| Architecture | `X64` |
| Runtime / toolchain 版本 | `rustc 1.98.0`（2026-08-18）、`cargo 1.98.0`（2026-08-05）、`node v26.15.1`（`EBADENGINE` 提示要求 `>=24 <25`）、`npm 11.21.3`、`Python 3.15.3`、WebView2 `158.0.4370.61`、Bandizip CLI `bz 8.0(Beta,x64)` |
| Source branch | `chore/windows-validation-and-v070-pre1-prep`（基于 `origin/dev`） |
| Source commit | `b189f30bc1cb4d0a22b858d4c107c16b58d29778`（含 `#141`–`#144`） |
| 是否包含未提交修改 | 初跑为纯净 `b189f30`；随后修复 3 个滞后 E2E 文件（`restart-settings.spec.ts`、`acl-settings.spec.ts`、`run-tui-transcript.ts`）并复跑转绿 |
| Windows 验证 worktree | `E:\Shiraishi\VSCode Workspace\CopyPolish-win-val-b189f30`（主工作区未改动） |
| 关键 artifact / 本地产物路径 | 视觉 artifact `e2e\artifacts\embedded\1797659702014-gui-visual-artifacts`、快捷键控制台 artifact `e2e\artifacts\embedded\1797659657131-settings-shortcut-console`、TUI transcript artifact `e2e\artifacts\tui-transcript\1797660703596`；本地打包 `CopyPolish-windows-x64.7z`（`2,455,357` B）与 `CopyPolish-tui-windows-x64.7z`（`903,015` B）（已按规则在文档落盘后清理） |

#### Validation Results

| ID | 验证项目 | 状态 | 执行命令 | 简要结果 |
| --- | --- | --- | --- | --- |
| A1 | 核心门禁 `checks` / `frontend` / `audit` | `PASS` | `python scripts/verify.py --profile checks` / `frontend` / `audit` | `checks` PASS（3.3s）；`frontend` 123/123 + build 679ms（31.8s）；`audit` PASS（Allowed RustSec warnings: 2） |
| W1 | 依赖安装与 E2E 类型检查 | `PASS` | `npm ci --prefix e2e && npm run typecheck --prefix e2e` | 退出码 0（10.9s）；修复 3 个 E2E 后复跑 typecheck 仍为 0 |
| W5 / A1 | Rust/TUI 测试与性能门禁 | `PASS` | `python scripts/verify.py --profile rust`（含 `cargo test --features tui`） | default `160 passed, 0 failed`（137+6+8+6+3）；tui `236 passed, 0 failed`（208+5+6+8+6+3）；性能门禁 `87.00–209.20 ms/round` |
| W3 / Q5 | 简繁 feature Rust 与 GUI | `PASS` | `python scripts/verify.py --profile feature`；`npm run build:app:simplified-trad --prefix e2e` + `simplified-trad-conversion.spec.ts` | `opencc-fmmseg 0.13.1` 编译与测试通过（160 / 236）；GUI `2/2` passing（`s2t`/`t2s` 真实 IPC） |
| W2 | 默认 embedded GUI | `PASS` | `npm run build:app --prefix e2e` + `selection-and-persistence.spec.ts` | `3/3` passing（`msedge 158.0.0.0`） |
| W4 / Q9 | 标准 W3C provider smoke | `PASS` | `npm run build:app:webdriver --prefix e2e` + `npm run test:webdriver --prefix e2e` | `2/2` passing（端口 `64088`） |
| A3 | 设置重启恢复 | `PASS`（修复后） | `npm run test:restart-settings --prefix e2e` | 初跑 `read` FAIL（隐私默认 `restore_last_input: false` + 选择器误匹配 `rule-hit-*`）；修复后 `write 1/1` + `read 1/1` 通过 |
| A5 | 设置快捷键控制台 | `PASS` | `npm run test:settings-shortcut-console --prefix e2e` | `1/1` passing，无 React `act` warning |
| W6 | 损坏设置 / ACL / 视觉 artifact / TUI transcript | `PASS`（修复后） | `test:corrupt-settings`、`test:acl-settings`、`test:gui-visual-artifacts`、`test:tui-transcript` | `3/3`、`1/1`（初跑断言泄露路径，修复断言脱敏提示后通过，deny ACE 已恢复）、`1/1`（DPI 200%）、`4/4`（初跑期望退出码 1，对齐 M2 退出码 2 后通过） |
| Q1 / Q11 | PowerShell 7 CLI 实测（中文/空格路径 + CRLF + junction） | `PASS` | `copypolish-tui.exe` `--preset` / `--check` / `--diff` / `--stats=json` / `--in-place` | 预设 0 / 未知预设 2；`--check` 0/1/2；`--diff` 退出 1（6 行）；`--stats=json \| ConvertFrom-Json` 解析成功；目录 `--in-place` 保留 CRLF 与 clean mtime；NTFS junction 拒绝退出 2 且遍历跳过 |
| W7 / W8 | 本地发布构建、Bandizip `.7z` 打包与结构核验 | `BLOCKED`（校验脚本版本项） | `build_release_local.ps1 v0.7.0-pre1`；`bz.exe c -l:9 -fmt:7z` + `bz.exe l`；`verify_release_assets.py v0.7.0-pre1` | Release GUI（`11,249,152` B）与 TUI（`3,177,472` B）编译成功；因本机无 `7z.exe`，使用 `bz.exe` 打包并核验根目录均仅含单 exe（无污染）。`verify_release_assets.py` 因仓库基线仍为 `0.7.0-dev.1` 而报版本不一致，且跳过 `.7z` 结构检查 |
| `WIN-MANUAL-002` / `004` | GUI 人工快测 | `PASS` | 人工启动 `chinese-copywriting-formatter.exe`（临时设置目录） | 默认/最小窗口、窄屏堆叠、标题栏拖动与最小化/最大化/关闭、纯文本剪贴板均确认正常 |
| `Q10` | M1 GUI 差异高亮人工复核 | `FAIL` | 同上 | 剪贴板粘贴确认为纯文本；但用户反馈手动模式下点击「高亮差异」未明显显示差异高亮（需后续排查 `useFormatter` toggle / 空格插入高亮对比度） |
| `WIN-MANUAL-001` | Windows Terminal TUI 人工快测 | `FAIL` | Windows Terminal 启动 `copypolish-tui.exe`（临时设置目录） | `Ctrl+?` 无法打开帮助（`src-tauri/src/tui/events.rs:91` 仅匹配 `Char('?')+CONTROL`，未覆盖 Windows Terminal 常见 `Char('/')`/`\x1f` 键码）；用户反馈似乎无法复制/粘贴 emoji；其余步骤 PASS |

#### Errors

1. **已在本轮闭环的 3 处滞后 E2E 断言**：
   - `e2e/specs/restart-settings.spec.ts`：未开启隐私默认关闭的 `restore_last_input`，且旧选择器 `[data-testid^="rule-"]` 误匹配 M1 新增 `rule-hit-*` 元素；已修复并通过（write 1/1、read 1/1）。
   - `e2e/specs/acl-settings.spec.ts`：断言错误消息包含 `rules.yaml`，与 `CommandError` 脱敏策略冲突（`settings-path` 已正确暴露路径）；已修复并通过（1/1）。
   - `e2e/scripts/run-tui-transcript.ts`：`missing-input-error` 期望退出码 `1`，与 M2 统一参数/IO 错误退出码 `2` 冲突；已修复并通过（4/4）。
2. **本轮新发现的人工问题（留待后续专项修复 PR）**：
   - `Q10` GUI「高亮差异」：截图显示按钮可见、`改动 4 处` 统计正常，但手动模式下「高亮差异」未明显展示；建议后续排查开关切换是否触发 `includeDiff` 重取及纯空格 `<mark>` 视觉对比度。
   - `WIN-MANUAL-001` TUI：`Ctrl+?` 在 Windows Terminal 下无法打开帮助（需兼容 `Ctrl+/` 与 `0x1f` 输入序列）；emoji 复制/粘贴体验需独立复现与排查。

#### Not Executed / Blocked

| 项目 | 原因类别 | 说明 |
| --- | --- | --- |
| `verify_release_assets.py v0.7.0-pre1`（完整通过） | 前置条件缺失 | 仓库开发基线仍为 `0.7.0-dev.1`（未进入正式发布 tag），且本机未安装 `7z.exe`（已用 Bandizip `bz.exe` 完成 `.7z` 打包与根目录结构核验） |
| `WIN-MANUAL-003` | Deferred | 无许可或脱敏真实 PDF/CAJ 语料 |

### 5.4 2026-12-19 — 定向修复与人工复测（`Q10` / `WIN-MANUAL-001`，基线 `origin/dev` `eb1d51a`）

本轮针对 §5.3 人工验收暴露的 `Q10` 与 `WIN-MANUAL-001` 在独立 `git worktree` 中完成根因修复、自动化回归、Release 二进制重编译与用户人工复测；未推送 `master`，未创建 tag / Release。

#### Validation Environment

| 项 | 值 |
| --- | --- |
| 验证日期 | 2026-12-19 |
| Windows version | Windows 10 Pro for Workstations（DisplayVersion `Dev`，CurrentBuild `29716`，UBR `1013`） |
| Architecture | `X64` |
| Runtime / toolchain 版本 | `rustc 1.98.0`、`cargo 1.98.0`、`node v26.15.1`、`npm 11.21.3`、`Python 3.15.3`、WebView2 `158.0.4370.61` |
| Source branch | `fix/gui-diff-highlight-and-tui-win-terminal`（基于 `origin/dev`） |
| Source commit | `eb1d51af89364ca8f586f6985eb723c84b125735` + 本次 `Q10` / `WIN-MANUAL-001` 修复提交 |
| 是否包含未提交修改 | 复测时为未提交修复工作树；文档落盘并清理产物后按主题提交推送 PR 至 `dev` |
| Windows 验证 worktree | `E:\Shiraishi\VSCode Workspace\CopyPolish-fix-eb1d51a`（主工作区未改动） |
| 复测二进制路径 | GUI：`src-tauri\target\release\chinese-copywriting-formatter.exe`（`11,249,664` B）；TUI：`src-tauri\target\release\copypolish-tui.exe`（`3,195,392` B）（复测完成后已随 `clean.py --generated` 清理） |

#### Validation Results

| ID | 验证项目 | 状态 | 执行命令 | 简要结果 |
| --- | --- | --- | --- | --- |
| A1 | 核心门禁 `checks` / `frontend` / `audit` / `rust` / `feature` | `PASS` | `python scripts/verify.py --profile checks` / `frontend` / `audit` / `rust` / `feature` | `checks` PASS（4.3s）；`frontend` `124/124` + build `1.22s`；`audit` PASS（Allowed RustSec: 2）；`rust` 与 `feature`（`opencc-fmmseg 0.13.1`）退出码 0 |
| W1 | E2E 类型检查 | `PASS` | `npm ci --prefix e2e && npm run typecheck --prefix e2e` | 退出码 0 |
| `Q10` | M1 GUI 差异高亮人工复测 | `PASS` | 人工启动新版 `chinese-copywriting-formatter.exe` | 手动模式下纯空格高亮、浅色/深色主题对比度、按钮激活态与纯文本复制均正常 |
| `WIN-MANUAL-001` | Windows Terminal TUI 人工复测 | `PASS` | Windows Terminal 启动新版 `copypolish-tui.exe` | `F1` / `Ctrl+/` 打开与关闭帮助正常，中文粘贴及复制均完整；**已知限制**：emoji 粘贴/复制仍存在问题，待后续单独跟进 |

#### Errors

1. **历史失败已关闭（保留 §5.3 原始记录）**：
   - Previous Windows validation（§5.3 `b189f30`）：`FAIL`（`Q10` 手动模式纯空格高亮不可见；`WIN-MANUAL-001` `Ctrl+?` 打不开帮助且中文/emoji 剪贴板待排查）。
   - Fix：`frontend/src/index.css` 补齐 Tailwind v4 `@custom-variant dark` 与纯 CSS `.diff-insert-space` 指示，`App.tsx` 强化「高亮差异」激活态；`src-tauri/src/tui/events.rs` 扩展 `F1` / `Ctrl+/`（兼容 `Ctrl+?`、`CONTROL|SHIFT` 与 VT `\x1f`）并规范化 `Event::Paste` 的 `\r\n`→`\n`；`src-tauri/src/tui/clipboard.rs` 新增零新依赖的 Win32 `CF_UNICODETEXT` 原生剪贴板优先路径（失败回退 OSC 52）。
   - Current Windows status：`Q10` `PASS`；`WIN-MANUAL-001` `PASS`（emoji 问题单列为已知限制）。
2. **遗留已知限制（不阻塞本次 PR）**：
   - Windows Terminal 下 TUI 的 emoji 粘贴/复制仍显示异常（用户反馈与截图显示非 ASCII emoji 仍未正常保留），建议后续单独建立 Windows Terminal emoji/UTF-16 输入输出排查任务。

#### Not Executed / Blocked

| 项目 | 原因类别 | 说明 |
| --- | --- | --- |
| `verify_release_assets.py v0.7.0-pre1`（完整通过） | 前置条件缺失 | 待 `dev → master` 与候选 tag 确定后执行 `release.yml`（`publish=false`）演练 |
| `WIN-MANUAL-003` | Deferred | 无许可或脱敏真实 PDF/CAJ 语料 |

### 5.5 2026-12-21 — v0.7.0 发布前 Windows 最终集中验收（`Q12` / `Q13` / M3-3 + 依赖升级，基线 `origin/dev` `903b8e5`）

本轮在独立 `git worktree` 中基于最新 `origin/dev`（`903b8e5`，含 M3-1 `#163`、M3-2 `#164`、M3-3 `#165` 与 Dependabot 批次收口 `#166`）完成 Windows 原生全量自动化 E2E、裁剪态 capability 校验、`Q12` PowerShell 7 CLI 实测、Release GUI/TUI 人工快测与 TUI 帮助浮层对齐修复；未推送 `master`，未创建 tag / Release。

#### Validation Environment

| 项 | 值 |
| --- | --- |
| 验证日期 | 2026-12-21 |
| Windows version | Windows 10 Pro for Workstations（DisplayVersion `Dev`，CurrentBuild `29716`，UBR `1013`） |
| Architecture | `X64` |
| Runtime / toolchain 版本 | `rustc 1.98.0`、`cargo 1.98.0`、`node v26.15.1`、`npm 11.21.3`、`Python 3.15.3`、WebView2 `msedge 158.0.0.0` |
| Source branch | `docs/win-validation-v0-7-0-rc`（基于 `origin/dev`） |
| Source commit | `903b8e502f2c5e61ee697f6f7b48057bbed36dcc` + 本次 TUI 帮助浮层对齐修复与验证记录提交 |
| 是否包含未提交修改 | 验证完成落盘并清理产物后按主题提交推送 PR 至 `dev` |
| Windows 验证 worktree | `E:\Shiraishi\VSCode Workspace\copypolish-win-final-v070`（主工作区未改动） |
| 复测二进制路径 | GUI：`src-tauri\target\release\chinese-copywriting-formatter.exe`（`13,041,664` B，`tauri build --no-bundle`）；TUI：`src-tauri\target\release\copypolish-tui.exe`（`4,431,872` B）（复测完成后已随 `clean.py --generated` 清理） |

#### Validation Results

| ID | 验证项目 | 状态 | 执行命令 | 简要结果 |
| --- | --- | --- | --- | --- |
| W1 | 依赖安装与 E2E 类型检查 | `PASS` | `npm ci --prefix frontend && npm ci --prefix e2e && npm run typecheck --prefix e2e` | 27s，exit `0` |
| W2 | 默认 embedded GUI 回归（默认含简繁） | `PASS` | `npm run build:app --prefix e2e` + `startup-formatting` / `selection-and-persistence` / `simplified-trad-conversion` | `1/1`、`3/3`（`simplifiedTradConversion: true`）、`2/2`（s2t/t2s 真实输出） |
| W6 | 设置故障、重启恢复、ACL、视觉与控制台 | `PASS` | `test:corrupt-settings` / `test:restart-settings` / `test:acl-settings` / `test:gui-visual-artifacts` / `test:settings-shortcut-console` / `test:tui-transcript` | `3/3`、`2/2`（write 1/1 + read 1/1）、`1/1`、`1/1`（DPI 200%）、`1/1`（无 act warning）、`4/4` |
| Q5 | 裁剪态 capability 分支校验 | `PASS` | `npm run build:app:no-simplified-trad --prefix e2e` + `specs/selection-and-persistence.spec.ts` | `3/3`（`simplifiedTradConversion: false` 分支） |
| `Q12`（CLI） | 中文自定义预设 + 正则 + bidi/C0 清洗 | `PASS` | 临时目录拷贝 `copypolish-tui.exe` + `rules.yaml` 执行 `--preset 公众号排期` | 输入含 `U+202E` 与 `\x07`，输出 `发布版本2版本测试完成`，exit `0`，`hasBidi=False`、`hasBel=False` |
| `Q12`（人工） | GUI 预设持久化、IME 正则报错、WebView2 控制符粘贴复制、TUI 浮层中文名 | `PASS` | 人工启动隔离副本 `chinese-copywriting-formatter.exe` / `copypolish-tui.exe` | 全部通过；TUI 帮助浮层列对齐问题已随本轮修复 |
| `Q13`（人工） | 全局热键、系统托盘 DPI/Tooltip/菜单、非文本保护、最小化与彻底退出无残留 | `PASS` | 人工启动隔离副本 `chinese-copywriting-formatter.exe` | 全部通过，无残留进程/幽灵图标 |

#### Errors

1. **TUI 帮助浮层列未对齐（已修复）**：
   - 位置：`src-tauri/src/tui/ui.rs` `render_help`（`Space / Enter`、`a / d / n`、`F1 / Ctrl+/ / Esc` 空格数不一致）。
   - 修复：统一按 19 列对齐键名与说明文本。
2. **Release GUI 初次手动启动提示 `localhost` 拒绝连接（构建命令问题，非代码缺陷）**：
   - 原因：初次直接调用 `cargo build --release` 漏掉了 Tauri `custom-protocol` 内嵌前端协议；改用 `npm run tauri --prefix frontend -- build --no-bundle` 重新构建（`13,041,664` B）后启动正常。

#### Not Executed / Blocked

| 项目 | 原因类别 | 说明 |
| --- | --- | --- |
| `verify_release_assets.py`（完整通过） | 前置条件缺失 | 待 `dev → master` 与候选 `v0.7.0` tag 确定后执行 `release.yml` 演练与资产哈希校验 |
| `WIN-MANUAL-003` | Deferred | 无许可或脱敏真实 PDF/CAJ 语料 |

### 5.6 2026-12-25 — v0.8.0 集中 Windows 原生验收（`Q14`–`Q17`，基线 `origin/dev` `faca924`）

本轮在主工作区之外的独立 `git worktree` 中基于最新 `origin/dev`（`faca924`，包含 `v0.8.0` 阶段 0–4B 全部合并提交 PR #184–#192）完成 WebdriverIO 10 全量 embedded / W3C 自动化回归、Release `copypolish-tui.exe` 原生 CLI 与真实 Windows 剪贴板往返测试，以及启用 `custom-protocol` 的候选桌面 GUI 人工复核（M1–M4）；未合入 `master`，未创建 tag / Release。

#### Validation Environment

| 项 | 值 |
| --- | --- |
| 验证日期 | 2026-12-24 至 2026-12-25 |
| Windows version | `Microsoft Windows NT 10.0.29728.0` |
| Architecture | `X64` |
| Runtime / toolchain 版本 | `rustc 1.98.0`（2026-08-18）、`cargo 1.98.0`（2026-08-05）、`node v26.15.1`（`EBADENGINE` 提示要求 `>=24.22.1 <25`）、`npm 11.21.3`、WebView2 `159.0.4402.78`（`msedge 159.0.0.0`） |
| Source branch | `docs/v0-8-0-windows-validation`（基于 `origin/dev`） |
| Source commit | `faca924`（clean working tree，无业务代码修改） |
| 是否包含未提交修改 | 否（验证阶段代码零修改，仅回写本验证文档与 `docs/roadmap.md`） |
| Windows 验证 worktree | `E:\Shiraishi\VSCode Workspace\chinese_copywriting_formatter-win-val`（主工作区未改动） |
| 候选测试二进制路径 | GUI：`src-tauri\target\debug\chinese-copywriting-formatter.exe`（`--features custom-protocol`）；TUI：`src-tauri\target\release\copypolish-tui.exe`（`--features tui --release`） |

#### Validation Results

| ID | 验证项目 | 状态 | 执行命令 | 简要结果 |
| --- | --- | --- | --- | --- |
| W1 | 依赖安装与 E2E 类型检查 | `PASS` | `npm ci --prefix frontend && npm ci --prefix e2e && npm run typecheck --prefix e2e` | `frontend` 0 漏洞、`e2e` typecheck 退出码 `0` |
| W2 / W3 / A2 / `Q14` | WebdriverIO 10 + `tauri-plugin-wdio 2.0.0` embedded E2E | `PASS` | `npm run build:app --prefix e2e && npm run test --prefix e2e` | 4m13s，退出码 `0`：`selection-and-persistence` **3/3**、`simplified-trad-conversion` **2/2**、`startup-formatting` **1/1**（核心 **6/6**；6 个专用 runner-gated spec 按预期 skipped） |
| W4 / `Q14` | 标准 W3C WebDriver smoke | `PASS` | `npm run build:app:webdriver --prefix e2e && npm run test:webdriver --prefix e2e` | 1m21s，退出码 `0`：`specs/w3c/smoke.spec.ts` **2/2**（565ms） |
| A7 / `Q15` / `Q17` | Release TUI 构建与 Windows 原生 CLI / 剪贴板回归 | `PASS` | `cargo build --manifest-path src-tauri/Cargo.toml --features tui --release --bin copypolish-tui` + PowerShell 7 原生校验脚本 | **14/14** 全过：`--help`、`--list-rules=json`（25 条）、`--list-presets=json --config`（4 组含自定义）、`--config` 应用与 `--preset` 覆盖、缺失配置与 NTFS junction 拒绝（退出码 `2`）、`--conversion`（`s2twp`/`tw2sp`/`s2hk`）、`--clipboard --check`（退出码 `1` 且不改写）、`--clipboard` 写回与二次幂等（退出码 `0`）；无残留进程 |
| M1 / `Q15` | 地区简繁转换（GUI / TUI 人工复核） | `PASS` | 人工启动 `--features custom-protocol` 桌面二进制（隔离临时 `COPYPOLISH_E2E_SETTINGS_DIR`） | `s2twp` / `tw2sp` / `s2hk` 地区词转换与行内代码保护均正常 |
| M2 / `Q16` | 主工具栏与系统托盘预设切换 + 隐藏窗口同步 + 彻底退出 | `PASS` | 同上 | 工具栏与托盘「排版预设」二级菜单勾选同步、隐藏窗口切换恢复后一致、托盘退出无残留进程与幽灵图标 |
| M3 / `Q16` | 自定义预设 JSON 导入导出 / 同名冲突提示 + 内存撤销栈 / 原生 `Ctrl+Z` | `PASS` | 同上 | JSON 复制导出、删除后导入恢复、同名冲突明确提示、清空后「撤销」按钮恢复且未劫持 `<textarea>` 原生 `Ctrl+Z` |
| M4 / `Q16` | `tauri-plugin-dialog` 原生打开/保存对话框与取消态 | `PASS` | 同上 | 打开/保存对话框取消态安静无报错，导入前压入撤销栈，导出 UTF-8 内容与输出区完全一致 |

#### Errors

- 本轮无产品代码缺陷。
- 人工测试准备阶段，初次使用 `cargo build --bin chinese-copywriting-formatter`（未带 `--features custom-protocol`）导致桌面窗口尝试访问 `http://localhost:1420` 报 `ERR_CONNECTION_REFUSED`（构建参数疏漏，非代码缺陷）；补加 `--features custom-protocol` 重新编译后立即恢复正常并完成 M1–M4 全部验收。

#### Not Executed / Blocked

| 项目 | 原因类别 | 说明 |
| --- | --- | --- |
| W8 `verify_release_assets.py`（完整通过） | 前置条件缺失 | 待本次验证记录合入 `dev` 后推进 `dev -> master` 并执行 `v0.8.0` 的 `release.yml`（`publish=false`）演练与统一资产校验 |
| `WIN-MANUAL-003` | Deferred | 无许可或脱敏真实 PDF/CAJ 语料 |

### 5.7 2026-12-25 — v0.9.0 集中 Windows 原生验收（`Q18`–`Q19`，基线 `origin/dev` `51f524a`）

本轮在主工作区之外的独立 `git worktree` 中基于最新 `origin/dev`（`51f524a`，包含 `v0.9.0` 阶段 0–2 全部合并提交 PR #198–#200）完成独立 `copypolish.exe` 纯 CLI 原生回归、WebdriverIO 10 Embedded / W3C 自动化回归，以及启用 `custom-protocol` 的 Release 桌面二进制窗口文件拖放人工复核（D1–D5）；未合入 `master`，未创建 tag / Release。

#### Validation Environment

| 项 | 值 |
| --- | --- |
| 验证日期 | 2026-12-25 |
| Windows version | `Microsoft Windows NT 10.0.29728.0` |
| Architecture | `X64` |
| Runtime / toolchain 版本 | `rustc 1.98.0`（2026-08-18）、`node v26.15.1`（`EBADENGINE` 提示要求 `>=24.22.1 <25`）、WebView2 `159.0.4402.78` |
| Source branch | `docs/v0-9-0-windows-validation`（基于 `origin/dev`） |
| Source commit | `51f524a`（clean working tree，无业务代码修改） |
| 是否包含未提交修改 | 否（验证阶段代码零修改，仅回写本验证文档与 `docs/roadmap.md`） |
| Windows 验证 worktree | `E:\Shiraishi\VSCode Workspace\chinese_copywriting_formatter-v090-val`（主工作区未改动） |
| 候选测试二进制路径 | 独立纯 CLI：`src-tauri\target\release\copypolish.exe`（`4,142,592` B / `3.95 MiB`，`--no-default-features --features simplified-trad-conversion --release`）；TUI：`src-tauri\target\release\copypolish-tui.exe`（`4,476,928` B / `4.27 MiB`）；GUI：`src-tauri\target\release\chinese-copywriting-formatter.exe`（`13.14 MiB`，`--release --features custom-protocol`） |

#### Validation Results

| ID | 验证项目 | 状态 | 执行命令 | 简要结果 |
| --- | --- | --- | --- | --- |
| W1 | 依赖安装、前端构建与 E2E 类型检查 | `PASS` | `npm ci --prefix frontend && npm run build --prefix frontend && npm ci --prefix e2e && npm run typecheck --prefix e2e` | 退出码 `0` |
| `Q18` | 独立 `copypolish.exe` 原生 CLI / junction / 剪贴板与 TUI 一致性 | `PASS` | `cargo build --manifest-path src-tauri/Cargo.toml --no-default-features --features simplified-trad-conversion --release --bin copypolish` + PowerShell 7 原生回归 | 无参帮助退出 `0`；`--list-rules=json`（25 条）/`--list-presets=json`（3 组）；`--config` + `--conversion`（`s2twp`/`tw2sp`/`s2hk`）准确；NTFS junction（`--config <junc>\rules.yaml` 与 `--in-place <junc>`）均拒绝退出码 `2`；`--clipboard --check`（退出 `1` 且不改写）→ `--clipboard --conversion s2twp`（退出 `0`，写回 `在 GitHub 上使用軟體和記憶體`）→ 幂等 `--clipboard --check`（退出 `0`）并无损还原原剪贴板；与 `copypolish-tui.exe` 同输入输出完全一致 |
| W2 / W3 / A2 / `Q19` | WebdriverIO 10 Embedded E2E 回归（验证 `dragDropEnabled: true` 无副作用） | `PASS` | `npm run build:app --prefix e2e && npm run test --prefix e2e` | 退出码 `0`，核心 specs 全部通过 |
| W4 / `Q19` | 标准 W3C WebDriver smoke 回归 | `PASS` | `npm run build:app:webdriver --prefix e2e && npm run test:webdriver --prefix e2e` | 退出码 `0`，`2/2` 通过 |
| D1 / `Q19` | 桌面拖放悬停遮罩（浅/深色主题） | `PASS` | 人工启动 `--release --features custom-protocol` 桌面二进制（隔离临时设置目录） | 拖入窗口时输入区高亮提示层正常显示，移出后自动消失，浅/深色主题对比度正常 |
| D2 / `Q19` | 单文件拖入排版、基名提示与撤销恢复 | `PASS` | 同上（拖入 `01-normal.md`） | 正文自动载入并按规则排版，仅提示文件基名（无绝对路径），点击「撤销」恢复旧输入 |
| D3 / `Q19` | 多文件拖入显式拒绝 | `PASS` | 同上（同时拖入 `01-normal.md` + `02-second.txt`） | 显式中文错误提示，当前输入保持不变 |
| D4 / `Q19` | 异常文件拖入拒绝（目录 / 非 UTF-8 / 超 2 MiB / NTFS junction） | `PASS` | 同上（依次拖入 `03-folder`、`04-invalid-utf8.bin`、`05-oversized-3mb.txt`、`06-junction\inside-junction.txt`） | 全部安全拒绝并展示清晰中文错误提示，当前输入保持不变 |
| D5 / `Q19` | 既有「导入文件」/「导出文件」按钮回归 | `PASS` | 同上 | 打开/保存对话框取消态安静无报错，读写均正常；临时测试夹与隔离设置目录已清理 |

#### Errors

- 本轮无产品代码缺陷。

#### Not Executed / Blocked

| 项目 | 原因类别 | 说明 |
| --- | --- | --- |
| W8 `verify_release_assets.py`（11 项资产完整校验） | 前置条件缺失 | 待本次验证记录合入 `dev`、完成 `release/v0-9-0` 版本准备并推广 `dev -> master` 后，执行 `release.yml`（`publish=false`）演练与统一资产校验 |
| `WIN-MANUAL-003` | Deferred | 无许可或脱敏真实 PDF/CAJ 语料 |

### 5.8 2027-01-02 — v0.10.0 集中 Windows 原生验收（`Q20`–`Q21`，基线 `origin/dev` `4926d42`）

本轮在主工作区之外的独立 `git worktree` 中基于最新 `origin/dev`（`4926d42`，包含 `v0.10.0` 阶段 0–3 全部合并提交 PR #210–#213）完成前端依赖 / Biome Lint / 构建 / E2E 类型检查、独立 `copypolish.exe` 与 `copypolish-tui.exe` Release 构建及 Phase 1–3 Windows 原生 CLI 回归、WebdriverIO 10 Embedded E2E 全量与设置重启/损坏/NTFS ACL 专项回归、以及标准 W3C WebDriver smoke 回归；未合入 `master`，未创建 tag / Release。

#### Validation Environment

| 项 | 值 |
| --- | --- |
| 验证日期 | 2027-01-02 |
| Windows version | `Microsoft Windows NT 10.0.29728.0` |
| Architecture | `X64` |
| Runtime / toolchain 版本 | `rustc 1.98.0`（2026-08-18）、`cargo 1.98.0`（2026-08-05）、`node v26.15.1`（`EBADENGINE` 提示要求 `>=24.22.1 <25`）、`npm 11.21.3`、`Python 3.15.3`、WebView2 `159.0.4402.78`（`msedge 159.0.0.0`） |
| Source branch | `docs/v0-10-0-windows-validation`（基于 `origin/dev`） |
| Source commit | `4926d425a271da5f91615040d8294f9edb63aec2`（clean working tree，零业务代码修改） |
| 是否包含未提交修改 | 否（验证阶段零业务代码修改，仅回写本验证文档） |
| Windows 验证 worktree | `E:\Shiraishi\VSCode Workspace\CopyPolish-v0.10.0-val`（主工作区未改动） |
| 候选测试二进制路径 | 独立纯 CLI：`src-tauri\target\release\copypolish.exe`（`4,926,976` B / `4.70 MiB`，`--no-default-features --features simplified-trad-conversion --release`）；TUI：`src-tauri\target\release\copypolish-tui.exe`（`5,266,432` B / `5.02 MiB`，`--features tui --release`）；E2E Debug GUI：`src-tauri\target\debug\chinese-copywriting-formatter.exe`（验证完毕后均已通过 `python scripts/clean.py --generated` 清理） |

#### Validation Results

| ID | 验证项目 | 状态 | 执行命令 | 简要结果 |
| --- | --- | --- | --- | --- |
| W1 | 依赖安装、Biome Lint、前端构建与 E2E 类型检查 | `PASS` | `npm ci --prefix frontend && npm run lint --prefix frontend && npm run build --prefix frontend && npm ci --prefix e2e && npm run typecheck --prefix e2e` | 58s，退出码 `0`：`frontend` 0 漏洞、Biome Lint 96 文件 0 错误、`vite v8.4.6` 构建 1.94s、`e2e` typecheck 通过 |
| `Q20` | 独立 `copypolish.exe` / `copypolish-tui.exe` Release 构建与 Phase 1–3 Windows 原生回归 | `PASS` | `cargo build --manifest-path src-tauri/Cargo.toml --no-default-features --features simplified-trad-conversion --release --bin copypolish`、`cargo build --manifest-path src-tauri/Cargo.toml --features tui --release --bin copypolish-tui` + PowerShell 7 原生回归脚本 | `copypolish.exe`（`4,926,976` B / `4.70 MiB`，`tauri-build` 可选化后编译链路零 `tauri-build`/`tauri`）与 `copypolish-tui.exe`（`5,266,432` B / `5.02 MiB`）均构建成功；Phase 2（TOML `+++`、Obsidian `[[...]]`/`![[...]]`、Markdown 脚注 `[^note-1]`、Callout `> [!NOTE]+`、Typst 块级/行内公式与 `$100`/`$200` 货币防误伤及幂等性、`hk2s`/`s2tw`/`tw2s` 对比 `s2twp`/`tw2sp` 并叠加双链保护）全部通过；Phase 3（默认 `.typ` 发现、`.gitignore` + `.copypolishignore` `!pattern` 反向覆盖、Windows 反斜杠 `--include 'docs\**\*'` / `--exclude 'docs\drafts\**'`、`--no-ignore`、显式单文件不被 ignore 跳过、NTFS junction 目录遍历跳过及 `--in-place`/`.gitignore` 拒绝退出码 `2`）全部通过；`copypolish.exe` 与 `copypolish-tui.exe` 同输入输出与 JSON 统计 100% 一致；临时目录与 junction 已清理 |
| W2 / W3 / A2 / `Q21` | WebdriverIO 10 Embedded E2E 全量与设置专项回归（`similar 3.3.0` / `user_settings` 拆分 / `useAppController`） | `PASS` | `npm run build:app --prefix e2e && npm run test --prefix e2e && npm run test:restart-settings --prefix e2e && npm run test:corrupt-settings --prefix e2e && npm run test:acl-settings --prefix e2e` | 4m42s，退出码 `0`（`msedge 159.0.0.0`）：核心 specs **6/6**（`selection-and-persistence` **3/3**、`simplified-trad-conversion` **2/2**、`startup-formatting` **1/1**；6 个专用 runner-gated spec 在 `npm run test` 中按预期 skipped）；`test:restart-settings` **2/2**（write 1/1 + read 1/1）；`test:corrupt-settings` **3/3**；`test:acl-settings` **1/1**（deny ACE 已恢复） |
| W4 / `Q21` | 标准 W3C WebDriver smoke 回归 | `PASS` | `npm run build:app:webdriver --prefix e2e && npm run test:webdriver --prefix e2e` | 1m25s，退出码 `0`（端口 `65526`，`msedge 159.0.0.0`）：`specs/w3c/smoke.spec.ts` **2/2**（642ms） |
| A8 | 生成物与临时产物清理 | `PASS` | `python scripts/clean.py --generated` | 退出码 `0`，构建产物与临时 E2E 产物已清理 |

#### Errors

- 本轮无产品代码缺陷。

#### Not Executed / Blocked

| 项目 | 原因类别 | 说明 |
| --- | --- | --- |
| W8 `verify_release_assets.py`（11 项资产完整校验） | 前置条件缺失 | 待本次验证记录合入 `dev`、完成 `release/v0-10-0` 版本准备并推广 `dev -> master` 后，执行 `release.yml`（`publish=false`）演练与统一资产校验 |
| `WIN-MANUAL-003` | Deferred | 无许可或脱敏真实 PDF/CAJ 语料 |

## 6. Final Review 检查项

每次记录完成后逐项确认：

1. 小节包含 Validation Environment / Validation Results / Errors / Not Executed / Blocked 四段；
2. 所有适用清单项都有状态，且状态取自 §2；
3. `FAIL` / `BLOCKED` / `NOT RUN` 都写明了原因；
4. 没有把失败项、`finished=0` 或未执行项记为 `PASS`；
5. Windows 专属项（WebView2、MSVC、NTFS ACL/reparse point、DPI、Windows Terminal、剪贴板、Windows 进程）没有被 Linux/WSL 结果替代；
6. Linux 侧 Git diff 只包含预期文档改动，无业务代码修改；
7. artifact 与日志路径已记录，测试产物已按 `python3 scripts/clean.py --generated` 清理；
8. 没有写入未经采集的机器版本、命令计数或 artifact 路径（无法获得时写 `unknown` 并说明原因）；
9. Windows Validation Queue 与集中验证计划（§4）已反映本轮变更，并已合并高度相关的验证项；
10. 因 Computer Use / GUI automation 不可用而 `BLOCKED` 的项已记录 blocker、是否重试、是否存在非 GUI 替代验证与手动步骤（§4.5 / §4.6），且在用户反馈前未被标记为 `PASS`。

## 7. 维护规则

- 每次 Windows 验证只**追加**一个新的 §4 小节，不重写历史小节；失去追溯价值的历史内容迁入 `docs/archive/validation/`；
- 不复制 Runbook 的命令细节与完整日志，只保留关键错误、相关 stack trace 摘要、日志文件路径和必要上下文；
- 不在本文固定易失真的 “latest”、Pipeline ID、Release ID 等状态；
- 当项目的 Windows 门禁发生变化时，同步更新本文 §3、[../testing.md](../testing.md) §2.2 和 [../windows-e2e-runbook.md](../windows-e2e-runbook.md)，保持单一事实来源；
- 本文的职责登记在 [../README.md](../README.md) 的文档职责表中。