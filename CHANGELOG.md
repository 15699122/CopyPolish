# Changelog

本文件记录 CopyPolish 的重要用户可见变化、兼容性变化和工程维护变化。详细历史仍以 Git 提交和 GitHub Release 为准。

## [0.10.0] - 2027-01-02

### Added

- 阶段 3 `copypolish` 独立 CLI 增强与轻量 pre-commit 钩子：
  - 新增零外部依赖的纯 Rust 过滤模块 `src-tauri/src/cli/filter.rs`，为 `copypolish` 与 `copypolish-tui` 对等新增 `--include <GLOB>`、`--exclude <GLOB>`（支持 `*` / `**` / `?` / `[abc]` / `[!a-z]` 与 Windows/Unix 路径分隔符归一化）与 `--no-ignore` 参数；目录遍历默认逐层读取 `.gitignore` 与 `.copypolishignore`（同层后者优先，支持目录剪枝与 `!pattern` 反向规则，拒绝 symlink/reparse point 且限 256 KiB/严格 UTF-8，显式单文件不受 ignore 静默跳过）；默认文档扩展名同步纳入 `.typ`；
  - `.pre-commit-hooks.yaml` 新增轻量独立 CLI 钩子 `copypolish-cli-check` 与 `copypolish-cli-fix`（同步覆盖 `.typ` 扩展名），同时 100% 保留既有 `copypolish-check` / `copypolish-fix` 兼容，更新 `tests/test_pre_commit_hooks.py` 与 `docs/integrations.md`。
- 阶段 2 新保护区间语法与其余 OpenCC 地区变体：
  - `src-tauri/src/engine/spans/` 新增 `extended.rs` 并扩展 `markdown.rs` / `math_latex.rs` / `arbitrate.rs`，支持 **TOML frontmatter（`+++`）**、**Obsidian 双链与嵌入（`[[...]]` / `![[...]]`）**、**Markdown 脚注标记（`[^id]` / `[^id]:`，正文继续排版）**、**Markdown / Obsidian Callout 块头标记（`> [!TYPE]` / `+` / `-`，标题与正文继续排版）** 以及 **Typst 数学公式（多行 `$\n...\n$` 与单行 `$ expr $`）**，并强化美元货币防误伤边界（`$100 ... $200` 与 `$ 100 ... $ 200` 均不误判为公式）；
  - 端到端新增 `hk2s`（香港繁体转简体）、`s2tw`（简体转台湾正体，仅字形）与 `tw2s`（台湾正体转简体，仅字形）三种 OpenCC 转换变体，覆盖 Rust 引擎（沿用单 `OnceLock<OpenCC>` 与 `--no-default-features` 裁剪降级）、CLI `--conversion`、TUI 切换/展示与 GUI 设置选择器，补齐地区词差异对照与结构保护叠加回归语料。

### Changed

- 阶段 1 工程底座加固：
  - `src-tauri/Cargo.toml` 将 `tauri-build` 设为 `desktop` feature 可选构建依赖，纯 CLI（`--no-default-features --features simplified-trad-conversion`）依赖树零 `tauri-build` / `tauri` 桌面构建链依赖；
  - 将 `src-tauri/src/user_settings/mod.rs`（原 873 行）按职责拆分为 `model.rs`、`validation.rs`、`storage.rs` 与精简门面 `mod.rs`（74 行），对外公共 API 与行为 100% 向后兼容；
  - 前端引入 `@biomejs/biome` 静态 Lint 门禁（`frontend/biome.json` 仅启用推荐 linter 规则并关闭 formatter，新增 `npm run lint --prefix frontend` 并接入 `scripts/verify.py --profile frontend`），同步修复 `useAppController` Hook 依赖遗漏等 12 处检查项并刷新 `docs/licenses.md`。
- 开发基线版本推进至 `0.10.0-dev.1`，归档 `v0.9.0` 周期已完成路线图至 `docs/archive/release-plans/v0.9.0-roadmap.md`，并在 `docs/roadmap.md` 中确立 `v0.10.0` 阶段 0–4 实施计划（同步将 `docs/integrations.md` 示例版本引用更新至 `v0.9.0`）。
- 集中升级并清零开放 Dependabot 依赖（`#173`、`#204`–`#209`），同步刷新 `docs/licenses.md`：
  - Rust：`similar` `2.7.0` → `3.3.0`（`src-tauri/src/engine/outcome.rs` 零行为变更兼容）；
  - Frontend：`jsdom` `31.3.0`、`@testing-library/jest-dom` `8.0.0`、`@testing-library/user-event` `14.6.15`、`vite` `8.4.6`、`@types/react` `19.3.4`；
  - E2E：`@types/node` `24.19.5`。

### Release policy

- `v0.10.0` 正式发布候选（自 `v0.9.0` 演进）：完成阶段 0–3 全部开发与 2027-01-02 Windows 原生集中验收（`Q20`–`Q21` 全部 `WINDOWS_PASS`），发布说明见 [docs/archive/releases/v0.10.0.md](docs/archive/releases/v0.10.0.md)。

## [0.9.0] - 2026-12-25

### Added

- 阶段 2 桌面端窗口文件拖拽载入（最小权限原生方案）：
  - 在 `src-tauri/tauri.conf.json` 为 `main` 窗口显式启用 `"dragDropEnabled": true`，新增 `src-tauri/src/desktop/drag_drop.rs` 并在 `desktop/mod.rs` 的 `handle_window_event` 接入 `WindowEvent::DragDrop`（仅对 `main` 窗口生效，绝不向前端暴露任意路径读取命令）；
  - 复用 `file_io::read_text_file` 与 `commands::map_file_io_error`：空列表静默忽略，多文件拖入显式拒绝（「一次仅支持拖入单个纯文本文件。」），目录/符号链接/Windows junction/超 2 MiB/非 UTF-8 均拒绝并返回安全中文提示；悬停事件 `file-drag-hover` 仅在 `Enter`/`Leave`/`Drop` 发射布尔态（不含路径、不在高频 `Over` 广播），成功事件 `file-drop-result` 仅含文件基名与正文；
  - 前端 `lib/tauri/files.ts`、`useFileTransfer.ts` 与 `App.tsx` 接入悬停浅/深色高亮遮罩与拖放载入（成功自动压入纯内存撤销栈并提示文件名，失败保留当前输入并显示错误提示，演示模式安全降级），并补齐 Rust 单测与 Vitest 单测。
- 阶段 1 纯 CLI 轻量二进制解耦（方案 B-lite）：
  - 在 `src-tauri/Cargo.toml` 中新增 `desktop` default feature 门控 `tauri` / `tauri-plugin-dialog` / `tauri-plugin-global-shortcut` 及 `build.rs` 桌面构建逻辑，将纯 Rust CLI 命令层（`src-tauri/src/cli/`）、共享配置桥接（`src-tauri/src/shared_config.rs`）与剪贴板抽象（`src-tauri/src/clipboard.rs`）从 `tui/` / `desktop/` 中抽离；
  - 新增独立轻量 CLI 二进制 `copypolish`（`--no-default-features --features simplified-trad-conversion --bin copypolish`，零 `desktop` / 零 `tauri` / 零 GTK / 零 `tui` 编译依赖），无参数运行直接打印帮助并退出；`copypolish-tui` 复用 `crate::cli` 保持交互式终端界面与非交互 CLI 参数 100% 向后兼容；
  - 同步将 `CopyPolish-cli-windows-x64.7z` 与 `CopyPolish-cli-linux-x86_64.7z` 纳入 `release.yml`、`scripts/build_release_local.{sh,ps1}`、`scripts/verify_release_assets.py` 与单元测试（Release 资产由 9 项增至 11 项，保留 `CopyPolish-tui-*` 不变），并更新 `README.md`、`docs/integrations.md`、`docs/architecture.md` 与 `scripts/verify.py` 门禁覆盖。

### Changed

- 开发基线版本提升至 `0.9.0-dev.1`，归档 `v0.8.0` 周期已完成路线图至 `docs/archive/release-plans/v0.8.0-roadmap.md`，并在 `docs/roadmap.md` 中确立 `v0.9.0` 阶段 0–3 实施计划（纯 CLI 轻量二进制解耦与桌面端窗口文件拖拽载入）。

### Release policy

- `v0.9.0` 正式发布候选（自 `v0.8.0` 演进）：完成阶段 0–2 全部开发与 2026-12-25 Windows 原生集中验收（`Q18`–`Q19` 全部 `WINDOWS_PASS`），发布说明见 [docs/archive/releases/v0.9.0.md](docs/archive/releases/v0.9.0.md)。

## [0.8.0] - 2026-12-25

### Added

- 阶段 4B 开发者生态集成：
  - 新增根目录 `.pre-commit-hooks.yaml`（采用 `language: system` 调用 PATH 中的 `copypolish-tui`，提供 `copypolish-check` 与 `copypolish-fix` 两个钩子，默认匹配仓库支持的 7 种文本扩展名并支持通过 `args` 追加 `--config`/`--preset`/`--conversion`），并补充 `tests/test_pre_commit_hooks.py` 校验语法、必需字段、扩展名正则与 CLI 参数一致性；
  - 新增 `docs/integrations.md`（同步在 `README.md` 与 `docs/README.md` 添加导航入口），提供项目级 `rules.yaml` + `pre-commit`、GitHub Actions / GitLab CI（含 `SHA256SUMS` 校验与 `--stats=json`）、VS Code Tasks 与 Obsidian Shell Commands 集成模板。
- 阶段 4A CLI 参数对等补齐与子模块拆分：
  - 为 `copypolish-tui` 补齐 `--config <路径>`（严格加载项目级 `rules.yaml`，复用符号链接/Windows reparse point 拒绝、2 MiB 上限与 YAML 校验，缺失或非法直接退出码 `2` 且与 `--no-config` 互斥）、`--conversion <none|t2s|s2t|s2twp|tw2sp|s2hk>`（`--no-default-features` 构建下传入非 `none` 直接报错退出 `2`）、`--list-rules[=<text|json>]` / `--list-presets[=<text|json>]`（只读查询后退出 `0`，`--list-presets` 尊重 `--config`/`--no-config`）以及 `--clipboard`（复用 `arboard` + 重试与 1 MiB 保护，配合 `--check`/`--diff`/`--stats` 只检不回写，单独使用仅在有改动时回写）；
  - 完善 CLI 配置与预设优先级链（规则集：`--rules` > `--preset` > `--config`/共享 `rules.yaml` > 默认，再叠加 `--disable`/`--enable`；自定义替换：`--preset` > `--config`/共享 `rules.yaml` > 空；简繁转换：`--conversion` > `--preset` > `--config`/共享 `rules.yaml` > `none`），并在零 `clap` 依赖下将 `src-tauri/src/tui/cli/` 拆分为 `args.rs`、`list.rs`、`clipboard_cmd.rs`、`request.rs`、`io_batch.rs`、`report.rs`、`mod.rs`；同步更新 `README.md` 与 `cli_batch.rs` 集成测试。
- 阶段 3C 显式纯文本文件导入/导出与前端热点模块拆分：
  - 仅在桌面端 Rust 引入 `tauri-plugin-dialog 2.9.0`（不向前端暴露 `tauri-plugin-fs` 权限，也不启用会与 Windows WebView2 HTML5 拖拽冲突的 `dragDropEnabled`）；新增 `src-tauri/src/file_io.rs` 与 `import_text_file` / `export_text_file` 命令，默认筛选 `md`/`txt`/`tex`/`rst`/`adoc`/`markdown`/`org` 纯文本，后端严格校验 UTF-8、2 MiB 文件大小上限与拒绝符号链接/Windows reparse point，导出采用同目录临时文件 + `sync_all` + `rename` 原子写入，取消对话框返回明确取消态而不报错；
  - 主界面输入区新增「导入文件」按钮（导入前自动将旧输入压入阶段 3B 的纯内存撤销栈），输出区新增「导出文件」按钮，演示模式保持禁用态；
  - 将前端热点模块 `frontend/src/lib/tauri.ts` 拆分为 `frontend/src/lib/tauri/{types,core,format,settings,desktop,files,index}.ts`（外部 `@/lib/tauri` 导入路径零破坏），并将 `useSettingsActions.ts` 拆出 `useRuleAndPresetActions.ts` / `usePreferenceActions.ts`、`useAppController.ts` 拆出 `useDesktopSync.ts` / `useFileTransfer.ts`；同步刷新 `docs/licenses.md` 与 `docs/architecture.md`。
- 阶段 3B 自定义预设 JSON 导入导出与纯内存轻量撤销栈：
  - Rust 端新增 `export_user_presets_json` / `import_user_presets_json` 命令，支持单条与全部自定义预设的版本化 JSON 导出/导入（仅含预设定义，绝不含 `last_input` 等个人数据），复用名称/容量上限（20 条）/大小上限（512 KiB）/未知规则剔除与正则安全校验，同名预设显式跳过不覆盖；设置弹窗新增「复制全部 JSON」「复制 JSON」与粘贴导入面板，导入后同步刷新主工具栏与系统托盘预设菜单（演示模式只读禁用）；
  - 前端新增纯内存固定容量（20 条）撤销栈 `useInputHistory`，在「清空输入」「复制并清空」及大段输入变更节点记录快照，并在输入区提供显式「撤销」按钮（绝不写入 `localStorage` 或 `rules.yaml`，且不劫持 `<textarea>` 原生 `Ctrl/Cmd+Z`）。
- 阶段 3A 预设快捷切换与系统托盘同步：主界面顶部工具栏新增「当前预设」快捷选择器（列出内置预设与 `user_presets`，偏离预设时显示「自定义」态，演示模式降级禁用）；系统托盘使用 Tauri 2 原生 `SubmenuBuilder` + `CheckMenuItem` 提供「排版预设」二级菜单并在设置保存后动态刷新；托盘切换预设时由 Rust 后端单次落盘并通过 `settings-synced-from-tray`（仅含配置快照，绝不含正文）单向同步至前端内存态与实时重排，避免循环回写。
- 阶段 2A 地区简繁转换扩展：基于已内置的 `opencc-fmmseg`（零新增依赖与体积增量）在 `CharacterConversion` 中新增 `s2twp`（简体转台湾正体，含地区词）、`tw2sp`（台湾正体转简体，含地区词）与 `s2hk`（简体转香港繁体）三种互斥模式；引擎合并为单个 `OnceLock<OpenCC>` 统一调度且仅作用于可编辑区间；同步更新 ADR（`docs/decisions/simplified-trad-capability.md`）、GUI 设置选择器、TUI 转换循环与 `--no-default-features` 降级归一化。

### Changed

- 开发基线版本提升至 `0.8.0-dev.1`，归档 `v0.7.0` 周期已完成路线图至 `docs/archive/release-plans/v0.7.0-roadmap.md`，并在 `docs/roadmap.md` 中确立 `v0.8.0` 阶段 0–5 实施计划。
- 强化验证门禁（`scripts/verify.py`）：`--profile audit` 新增 `docs/decisions/e2e-audit-policy.json` 中 `review_after` 格式与到期日拦截（防止过期风险豁免静默通过）；`--profile rust` 新增 `cargo check --manifest-path src-tauri/Cargo.toml --features e2e-wdio`，使常规 CI 与 Dependabot PR 自动覆盖可选 E2E Rust 插件编译。
- 阶段 1 依赖升级与安全门禁清零：
  - Node 基线升级至 `24.24.0`（`.nvmrc`、`.gitlab-ci.yml`、`scripts/ci/build_windows_gitlab.ps1`），`frontend/package.json` 与 `e2e/package.json` 的 `engines.node` 统一为 `>=24.22.1 <25`；
  - 三端 E2E 工具链升级至 WebdriverIO `10.2.0`、`@wdio/tauri-service` / `@wdio/tauri-plugin` `2.0.0` 与 Rust `tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` `2.0.0` 稳定版，移除 `e2e/package.json` 全部 8 条历史 `overrides` 并彻底消除 `extract-zip` / `basic-ftp` 历史漏洞链；
  - 修复前端 `parse5` 高危告警（`GHSA-wp8c-jm64-5g84`，前端审计 0 漏洞），整合低风险 patch/minor 更新（`opencc-fmmseg` `0.13.3`、`typescript` `7.1.2`、`@radix-ui/*`、`@types/node` `26.6.12`、`expect` `30.5.2`、`tsx` `4.23.16`），并刷新 `docs/licenses.md` 与 `docs/decisions/e2e-audit-policy.json`（SBOM 校验通过）。
- 阶段 2B `spans.rs` 零行为变更拆分：将 1,214 行的 `src-tauri/src/engine/spans.rs` 按语法域拆分为 `src-tauri/src/engine/spans/{mod,arbitrate,semantic,markdown,math_latex,tests}.rs`（各子模块均 ≤ 500 行，远低于 `MAX_SOURCE_FILE_LINES = 1000`），保持外部导入路径、全部单测/属性测试与性能门禁无回退。

### Release policy

- `v0.8.0` 正式发布候选（自 `v0.7.0` 演进）：完成阶段 0–4B 全部开发与 2026-12-24 至 2026-12-25 Windows 原生集中验收（`Q14`–`Q17` 全部 `WINDOWS_PASS`），发布说明见 [docs/archive/releases/v0.8.0.md](docs/archive/releases/v0.8.0.md)。

## [0.7.0] - 2026-12-21

### Added

- M3-3 简繁转换默认启用与 TUI 正式脱离 Beta：
  - **M3-3A（简繁转换 GA）**：`src-tauri/Cargo.toml` 将 `simplified-trad-conversion` 纳入默认 features（GUI 与 TUI 统一开箱可用），保留 `--no-default-features` 裁剪构建与 `get_build_capabilities()` 运行时守卫；`scripts/verify.py --profile feature` 与 `.github/workflows/release.yml` 调整为反向验证 `--no-default-features`（含 `+ tui`）；E2E 新增 `build:app:no-simplified-trad` 并按 capability 分支断言；同步刷新 `docs/licenses.md`（426 Rust / 293 npm）与 `docs/decisions/simplified-trad-capability.md`。
  - **M3-3B（TUI Windows Emoji 与正式去 Beta）**：新增零依赖 `src-tauri/src/tui/win_input.rs`，在 Windows 上通过 `ReadConsoleInputW`（4 个 `kernel32` FFI）忽略代理 key-up、成对解码高低代理并批量聚合连续字符为 `Event::Paste`；`terminal.rs` 仅在非 Windows 端发送 `EnableBracketedPaste` / `DisableBracketedPaste`；`clipboard.rs` 为 `OpenClipboard` 增加 5×10 ms 有界重试（保持 `48 KiB` 上限）。经 2026-12-21 Windows Terminal 实测（含右键/`Ctrl+Shift+V`/`Ctrl+V` 粘贴 `🙂🚀`、`Win+.` 输入 emoji、`Tab`+`c` 复制往返及默认简繁 `乌龟 → 烏龜` 转换）全部通过，TUI 正式脱离 Beta。
- M3-2 显式全局热键与系统托盘剪贴板排版（默认关闭，纯 opt-in）：
  - **依赖与安全基线**：启用 `tauri` `tray-icon` feature，桌面端新增 `tauri-plugin-global-shortcut 2.4.1` 与纯文本 `arboard 3.6`（`default-features = false`，Linux 启用 `wayland-data-control`，无 `image` 编解码链）；验证 `glib` 仅保留 `0.22.9`（0 残留 `glib 0.18.5`），0 新增 npm 包与 WebView 插件权限；同步刷新 `docs/licenses.md`。
  - **显式单次剪贴板排版**：仅在用户按下全局热键（默认 `CtrlOrCmd+Alt+Shift+KeyF`，支持目标配置选择「当前规则配置」/内置预设/M3-1 自定义预设）或点击托盘菜单「立即排版剪贴板」时读取一次剪贴板（严禁后台轮询/监听）；内建重入守卫与 250ms 节流、1 MiB UTF-8 保护阈值，空/纯空白、非纯文本（图片/文件）、超阈值、引擎报错（含非法正则）或无改动时绝不覆盖原剪贴板。
  - **系统托盘与退出清理**：复用 `app.default_window_icon()` 动态创建/销毁托盘，提供「显示 / 隐藏主窗口」「立即排版剪贴板」「退出文案净排」菜单；`close_to_tray` 默认 `false` 且仅在托盘确实可用时拦截关闭；彻底退出时注销热键并移除托盘图标，零残留。Linux Wayland 下优雅降级并提示。
  - **轻量双通道反馈与设置 UI**：更新托盘 Tooltip 并向可见主窗口发送 `clipboard-format-result` 事件展示 3 秒轻量状态条（载荷不含正文，不引入 `tauri-plugin-notification`）。`rules.yaml` 新增可选字段 `global_hotkey` 与 `tray`（默认态不写入 YAML，配合 `sanitize_user_settings()` 与 `desktop_settings_sanitized` 软归一化）；全局热键位于「快捷键」分类，托盘与关闭行为位于「编辑与输出」分类底部（浏览器演示模式禁用并提示）。
  - `docs/validation/windows.md` 新增 `Q13`（`WINDOWS_VERIFICATION_PENDING`）。
- M3-1 自定义预设、可选 Regex 替换与安全控制符清洗：
  - **M3-1C（规则 23 → 25）**：新增两条默认关闭的清洗规则：`cleanup.bidi-controls`（删除 `U+200E`/`U+200F`/`U+061C`/`U+202A–U+202E`/`U+2066–U+2069`，同行含希伯来语/阿拉伯语等强 RTL 字母时整行保留；不进 `pdf-cleaning`）与 `cleanup.control-chars`（VT/FF/NEL 转 ASCII 空格，其余 C0 除 `\t`/`\n`、DEL、C1 删除；纳入 `pdf-cleaning`）。两者均排在 `cleanup.invisible-chars` 之前，受代码/URL/公式/Front Matter 保护，不是源码 Trojan Source 扫描器。
  - **M3-1B（可选 Regex 替换）**：`ReplacementPair` 新增可选字段 `is_regex`（默认 `false` 且为 `false` 时不写入 YAML）。开启后使用线性时间 Rust `regex`（`multi_line(true)`、`size_limit=512 KiB`、`dfa_size_limit=1 MiB`、`nest_limit=64`、上限 32 条 / 1 KiB），模板支持 `$1`/`${name}`/`$$` 并在编译期校验缺失捕获组，零长度匹配不替换；非法正则在格式化时严格报错（CLI 退出码 `2`，GUI 保留上次结果并提示），设置层不编译正则以免损坏整份 `rules.yaml`。新增 `validate_replacements` IPC 命令与 GUI 防抖行内提示。
  - **M3-1A（自定义预设）**：`UserSettings` 新增可选字段 `user_presets`（空时不写入 YAML），保存启用规则快照 `enabled`、`replacements`、`conversion`。名称 1–32 字符、不可重名（ASCII 大小写不敏感）、禁与内置预设 key/显示名冲突且不可 `user:` 开头，软上限 20 / 硬上限 100；新增 `sanitize_user_settings()`（软修复非法/冲突/重名/超限预设并产生 `user_presets_sanitized` 提示，同时调用 `enforce_input_privacy`）与 `validate_user_preset_name` 命令；`save_to()` 补齐序列化后 2 MiB 上限校验。GUI 支持保存/应用/删除（演示模式只读禁用），TUI 浮层分组展示并应用（只读），CLI `--preset` 支持内置优先→自定义名并完整展开预设（`--no-config` 仅认内置预设）。
  - **降级说明**：旧版本二进制读取含 `user_presets` 或 `is_regex: true` 的 `rules.yaml` 时可安全解析但保存会丢弃新字段，`is_regex: true` 会被当作字面量处理。
  - `docs/validation/windows.md` 新增 `Q12`（`WINDOWS_VERIFICATION_PENDING`）。
- M2 CLI 校验与批处理：
  - 引擎新增 `engine::render_unified_diff`，直接复用 M1 的 `similar` 算法及长度上限（200,000 code points）/超时（200 ms）降级保护；
  - `copypolish-tui` 非交互模式新增 `--check`（退出码 `0`=无需改动、`1`=存在改动、`2`=参数/IO/安全拒绝或运行时错误，stderr 打印可读命中摘要）、`--diff`（向 stdout 输出标准 unified diff）、`--stats` / `--stats=json` / `--stats-format <text|json>`（按规则与文件汇总 `rule_hits`，无正文且无 `--diff` 时输出到 stdout，与正文或 `--diff` 共存时输出到 stderr）；
  - 新增多文件（多次 `--input` 或位置参数）与目录递归批处理（默认文档扩展名白名单 `md,markdown,mdx,txt,rst,adoc,tex`，支持 `--ext` 覆盖，自动跳过隐藏目录、`node_modules`/`target`/`dist`、符号链接及二进制/非 UTF-8 文件）与 `--in-place` / `-i`（同目录原子写入、无改动不改 mtime、严格拒绝符号链接与 Windows reparse point）；
  - `README.md` 补充 CLI 校验/批处理用法与 Git pre-commit、GitHub Actions CI、VS Code、Obsidian、Neovim 调用示例；`docs/validation/windows.md` 登记 Q11（`WINDOWS_VERIFICATION_PENDING`）。
- M1 文本清洗与改动可观测性：
  - 新增两条默认关闭的来源文本清洗规则：`cleanup.invisible-chars`（清理零宽空格 `U+200B`、词连接符 `U+2060`、BOM `U+FEFF`、软连字符 `U+00AD`，以及非语义上下文中的 `ZWNJ`/`ZWJ`，严格保护 emoji ZWJ 序列、波斯语/天城文连接符与代码/URL/公式，不碰 NBSP 与双向/控制符）与 `cleanup.nbsp-to-space`（将 `U+00A0` / `U+202F` / `U+2007` 不可断空格归一为普通 ASCII 空格）。
  - 引擎新增 `engine::format_text_detailed` 与 Tauri command `format_text_detailed`（保留既有 `format_text` 签名与零观察者路径不变）：返回按规则命中统计 `rule_hits`、请求层命中统计 `request_hits` 以及基于 `similar`（纯 Rust / Apache-2.0）的带长度上限（200,000 code points）与超时（200 ms）保护的结构化 diff。
  - GUI 结果区新增「高亮差异」开关（偏好仅保存在前端 `localStorage`，不改动 `rules.yaml` schema）与按规则展示名汇总的命中摘要；开启高亮时以 `<mark>` / `<del>` 展示差异且不影响「复制结果」与「复制并清空」的纯文本语义；浏览器演示模式禁用高亮开关并展示边界提示。
  - TUI 状态栏新增最小改动摘要（`改动 N 处 / M 条规则` 或 `无改动`）。
- 新增 `python3 scripts/verify.py --profile feature`，覆盖此前无常规 CI 覆盖的 `simplified-trad-conversion` 可选 feature（clippy、测试与 TUI 构建）；依赖该 feature 的升级必须执行此 profile。
- Release workflow 支持预发布：正式版 `vX.Y.Z` 标记 `--latest`，含预发布后缀的 tag（如 `v0.7.0-pre1`）标记 `--prerelease --latest=false` 而不占用 latest；tag 守卫改用严格正则，替换原先会误接受 `v1x2y3`、`v1.2.3-` 的 shell 通配符；`publish=true` 时 `expected_sha` 改为必填，防止绕过演练批准直接发布。新增 `tests/test_release_prerelease.py` 覆盖这些门禁。
- 新增 `docs/archive/releases/v0.7.0-pre1.md` 预发布说明。
- GUI 中文布局与排版（v0.7.0）已在 Linux 完成实现与验证：主界面改为“原始文本 → 排版结果”双区布局，输出模式与布局可在顶部切换，手动模式提供“立即排版”；设置窗口改为按任务分类导航，规则批量操作只在规则分类出现；标题、说明与统计采用统一的中文字号与行距令牌。Windows 原生渲染、DPI 与剪贴板验证仍为 `WINDOWS_VERIFICATION_PENDING`，见 `docs/validation/windows.md` 队列 Q4。

### Changed

- **`pdf-cleaning` 预设行为变更（M3-1C）**：将 `cleanup.control-chars` 纳入内置 `pdf-cleaning` 预设（`cleanup.bidi-controls` 不纳入）；默认规则集、`copywriting` 与 `technical-docs` 预设行为不变。
- **`pdf-cleaning` 预设行为变更**：将 `cleanup.invisible-chars` 与 `cleanup.nbsp-to-space` 纳入内置 `pdf-cleaning` 预设，从 PDF/CAJ 复制的文本在应用该预设时会自动清理不可见噪声并将不可断空格归一为普通空格（默认规则集、`copywriting` 与 `technical-docs` 预设行为不变）。
- 依赖与许可证同步：引入纯 Rust `similar` 2.7.0（Apache-2.0，零传递依赖）用于结构化差异计算，同步刷新 `docs/licenses.md`（387 Rust / 293 npm）。
- 路线图调整（2026-12-19）：将 PDF 真实语料收集、`cleanup.cjk-internal-space` 正式验收与段内软换行标记为 Deferred（保留既有试实现与语料评测框架），规划 M1–M3 新主线里程碑，并在 `docs/validation/windows.md` 登记 Q10（M1 GUI 高亮渲染、DPI、剪贴板与 TUI 摘要，`WINDOWS_VERIFICATION_PENDING`）。
- 依赖升级：GitHub Actions `actions/setup-node` 7.1.0、`actions/upload-artifact` 7.0.2、`actions/download-artifact` 8.0.2；前端 `vite` 8.3.1、`vitest` 5.0.3、`@types/node` 26.6.3、`lucide-react` 1.49.0；Tauri 2.12.x 升级集（Rust `tauri` 2.12.2、`tauri-build` 2.7.1，JS `@tauri-apps/api` 2.12.1、`@tauri-apps/cli` 2.12.2）。Windows 原生构建与运行验证、`--profile feature` 补跑见 `docs/validation/windows.md` 队列 Q6。
- E2E 工具链协同升级：`@wdio/tauri-service` / `@wdio/tauri-plugin` 1.3.0 → 1.5.0（`e2e`）与前端 devDependency `@wdio/tauri-plugin` 1.4.0 → 1.5.0，与 Rust `tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` 1.5.0 对齐（provider 验证见 `docs/validation/windows.md` Q9）；`.github/dependabot.yml` 新增 `/e2e` npm ecosystem（`target-branch: dev`），安全修复到达 `master` 的路径成文于 `docs/upgrade-runbook.md` §8.2。
- 依赖升级：`actions/setup-python` 7.1.0、`@vitejs/plugin-react` 6.1.2、`@radix-ui/react-checkbox` 1.4.1、`@radix-ui/react-scroll-area` 1.4.0、`@tauri-apps/cli` 2.12.3、`serde_json` 1.0.154、`tauri-build` 2.7.2；`docs/licenses.md` 同步到 419 Rust / 291 npm。
- 集中依赖与工作流治理（2026-12-18）：GitHub Actions 升级 `actions-rust-lang/setup-rust-toolchain` 2.0.1 与 `actions/setup-node` 7.2.0；前端升级 `vite` 8.4.4、`lucide-react` 1.64.0、`jsdom` 30.1.3、`@types/node` 26.6.6、`@tauri-apps/api` & `@tauri-apps/cli` 2.12.4；Rust 升级 `cookie` 0.18.4、`unicode-width` 0.2.3、`tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` 1.5.1、`tauri-plugin-webdriver` 0.2.4；可选 feature 依赖 `opencc-fmmseg` 0.12.1 → 0.13.1（移除 native `zstd*` 与 `jobserver`，见 `docs/decisions/simplified-trad-conversion-spike.md` 更新节），同步刷新 `docs/licenses.md`。
- Tauri 2.13.1 专项升级（2026-12-18）：Rust 升级 `tauri` 2.12.5 → 2.13.1、`tauri-build` 2.7.4 → 2.8.1、`tauri-plugin-webdriver` 0.2.4 → 0.2.5，可选 E2E 依赖 `tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` 暂升至 `2.0.0-next.1`（仅 `--features e2e-wdio` 启用，不进入生产二进制，待 `2.0.0` 正式版发布后切回稳定版）；前端对齐稳定版 `@tauri-apps/api` 2.13.0 与 `@tauri-apps/cli` 2.13.1（JS 侧 `@wdio/tauri-*` 暂保持 `1.5.x`）；`docs/licenses.md` 同步刷新至 386 Rust / 293 npm。Windows 原生 GUI 交互回归纳入后续集中验证窗口。

### Fixed

- 修复 GUI「高亮差异」在深色主题与纯空格插入场景下不可见的问题（`Q10` 复测 `PASS`）：补齐 Tailwind v4 `@custom-variant dark`（适配 `[data-theme="dark"]`），为纯空格插入新增纯 CSS `.diff-insert-space` 视觉指示（不向 DOM 文本节点插入额外字符，保持 100% 纯文本复制），并强化「高亮差异」按钮激活态对比度。
- 修复 Windows Terminal 下 TUI 帮助快捷键与剪贴板中文粘贴/复制体验（`WIN-MANUAL-001` 复测 `PASS`）：帮助快捷键扩展支持 `F1` / `Ctrl+/`（兼容 `Ctrl+?`、`CONTROL|SHIFT` 与 VT `\x1f`），Windows 平台新增零新依赖的 Win32 `CF_UNICODETEXT` 剪贴板写入/读取优先路径（失败回退 OSC 52），`Event::Paste` 规范化 `\r\n`→`\n`；同步更新 TUI 底栏/帮助与 `README.md`。（注：Windows Terminal 下 emoji 粘贴/复制仍存在问题，待后续单独跟进。）
- 修复 3 项滞后于近期契约变更的 E2E 测试（2026-12-19 Windows 集中验收）：
  - `e2e/specs/restart-settings.spec.ts`：显式断言隐私默认 `restore_last_input` 未勾选后再开启验证重启恢复，并将规则选择器收窄为 `[data-testid^="rule-"][data-state]` 以避免误匹配 M1 `rule-hit-*` 元素；
  - `e2e/specs/acl-settings.spec.ts`：改为断言 `CommandError` 脱敏提示（不要求错误信息泄露 `rules.yaml` 路径，路径继续由 `settings-path` 暴露）；
  - `e2e/scripts/run-tui-transcript.ts`：`missing-input-error` 期望退出码更新为 `2`（对齐 M2 CLI 错误退出码规范）。
- 修复 `scripts/verify.py` 在 Windows 下直接以 `"npm"` 调用 `subprocess.run` 触发 `FileNotFoundError: [WinError 2]` 的问题：通过 `shutil.which` 跨平台解析 `npm`（Windows 自动解析为 `npm.cmd`），并为审计子进程显式指定 UTF-8 编码，使 `python scripts/verify.py --profile audit` 与 `--profile frontend` 在 Windows 下可一条命令直通。
- 修复 GitHub Actions Rust 缓存失效问题（#78）：在 `.github/workflows/ci.yml`（1 处）与 `.github/workflows/release.yml`（3 处）的 `setup-rust-toolchain` 步骤补齐 `cache-workspaces: src-tauri`。
- 修复设置分类化引入的两个问题：非规则分类不再显示会误改排版规则的「恢复默认」（改为仅在规则分类显示「恢复默认规则」），并为 GUI E2E 增加设置分类切换辅助，确保跨分类控件测试在控件挂载后再访问。

### Security

- 修复 E2E 工具链的传递依赖漏洞：对 `undici`（6.x/7.x 两条依赖线）、`brace-expansion`（1.x/2.x）与 `ip-address` 使用**同 major 版本区间**的 `overrides` 升级到修复版本，E2E 审计 advisory 从 16 个降为 2 个；override 后 `npm ci`、E2E typecheck 与关键包动态导入均通过。
- `extract-zip` 的 GHSA-7pqw-9j4j-h8q3 新增为限期风险接受（复核期限 2026-10-06）。该包 2.0.1 已是 npm 当前 latest，两个 advisory 均无 patched version，唯一自动修复是破坏性的 WebdriverIO 8 降级；风险范围限于 E2E 工具链，不进入生产应用与发布资产。详见 [decisions/e2e-audit-policy.json](docs/decisions/e2e-audit-policy.json) 与 [decisions/wdio-transitive-dependencies.md](docs/decisions/wdio-transitive-dependencies.md) §7。
- 恢复依赖审计门禁：前端 `source-map-js` 刷新到 1.2.2（GHSA-68fv-2mgg-jv7q，high）与 `smol-toml` 1.9.1（GHSA-r4xh-jqrq-34v2）；E2E `serialize-javascript` override 由 7.1.1 抬到 7.1.2（GHSA-gfhx-hw2g-v5hg）并新增同 major `smol-toml` override（1.9.1）。`basic-ftp`（GHSA-c475-qrg2-pj4r）与 `braces`（GHSA-vfj7-8cjw-p6xm）因上游无同 major 修复版，登记为限期风险接受（复核期限 2026-11-30）；`extract-zip` 两项既有接受同步续期至 2026-11-30。恢复后 `python3 scripts/verify.py --profile audit` 通过（RustSec 0 漏洞、前端与 E2E npm 审计通过、SBOM 716 组件、许可证清单一致）。
- 再次恢复依赖审计门禁（2026-10-26）：前端 `undici` 8.11.2 → 8.12.3（`GHSA-xjj6-f33q-929c` high 等 3 项）与 `vite` 8.3.1 → 8.3.5（8.3.0–8.3.2 的 6 项 advisory，含 launch-editor 的 Windows 相关项）；E2E overrides 抬到 `undici` 6.29.1 / 7.30.1、`serialize-javascript` 7.1.4、`ip-address` 10.7.5；`braces` 的 `GHSA-vfj7-8cjw-p6xm` 已被上游撤回并移出登记。恢复后 E2E 审计 17 个 high/critical 条目由 3 个已登记 advisory 覆盖。
- 安全告警集中复核与回迁（2026-12-18）：向 `dev` 回迁 E2E `cross-spawn` 7.0.6 → 7.1.2（消除 `GHSA-w3gc-668g-rf8f`、`GHSA-m6qr-m48x-3xhh` 两项 Windows 高危注入漏洞）、同 major 更新 E2E `ws`（消除 `GHSA-37g9-w4hg-h9qr` High）与 `semver`（消除 `GHSA-rfgr-cjwv-66j6` Moderate），以及 Rust `cookie` 0.18.2 → 0.18.4（`GHSA-8wcq-xq25-7fhm`）、`serde_json` 1.0.154 → 1.0.157（`RUSTSEC-2026-0649`/`0650`/`0659`）、`url` 2.5.8 → 2.5.9（`RUSTSEC-2026-0592`）、`rustix` 1.1.4 → 1.1.6、`tokio` 1.53.1 → 1.54.2；复核并续期 `e2e-audit-policy.json` 中 `extract-zip`、`basic-ftp` 及跨 major 中危传递依赖至 `2027-03-31`（详见 [decisions/wdio-transitive-dependencies.md](docs/decisions/wdio-transitive-dependencies.md) §10）。
- 彻底消除 `glib 0.18.5` soundness 告警（2026-12-18）：通过 `tauri 2.13.1`（`gtk 0.19.0` / `webkit2gtk 3.1.0` / `glib 0.22.9`）升级，`src-tauri/Cargo.lock` 中 `glib 0.18.5` 已 0 残留，`cargo audit` 警告从 5 条降至 2 条（消除 `RUSTSEC-2024-0429` / `GHSA-wrw7-89jp-8q8g` unsound，并连带消除 `chrono 0.4.45` `RUSTSEC-2026-0543` 与 `proc-macro-error 1.0.4` `RUSTSEC-2024-0370` 两条 unmaintained 警告），[decisions/glib-0.18-soundness-risk.md](docs/decisions/glib-0.18-soundness-risk.md) 已正式标记关闭。

### Release policy

- v0.6.2 已于 **2026-09-07** 正式发布，tag 指向 `master` 的 `0.6.2` commit，GitHub Release 同步上线。
- v0.7.0 正式发布（自 `v0.6.2` 演进）：完成 M1/M2/M3 主线、Tauri 2.13.1 迁移与 Windows 原生最终集中验收（`Q12`/`Q13` 均为 `WINDOWS_PASS`）。后续计划见 [roadmap.md](docs/roadmap.md)。

## [0.6.2] - 2026-09-07

### Release policy

- v0.6.2 是隐私、安全、依赖和供应链维护版本，不增加用户功能、不新增排版规则、不改变现有规则默认行为。

### Security

- 新增 `docs/security.md` 安全模型，明确资产、信任边界、输入资源限制、Tauri capabilities、供应链和安全响应要求。
- `scripts/verify.py --profile audit` 现在同时审计 Rust、frontend 和 E2E 依赖；E2E 已接受风险必须通过机器可读的 `docs/decisions/e2e-audit-policy.json` 登记，网络失败、非法 JSON 或未登记 high/critical 均不会被视为通过。
- 为 GUI、TUI 和 CLI 共用的格式化请求增加资源限制：正文最多 10 MiB、规则 key 最多 500 个、替换最多 200 项且每个字段最多 16 KiB；设置文件最多 2 MiB，快捷键绑定最多 128 字节。
- 设置加载与保存均执行资源校验，超限的设置文件会被安全拒绝，不进入格式化或持久化流程。
- 设置存储加固：Unix 设置/备份文件使用 `0600` 私有权限，设置/备份/symlink 目标拒绝写入，临时文件使用唯一名称并在写入失败时清理。
- 设置保存增加进程内并发串行化和临时文件唯一性计数器，并补充并发保存回归测试。
- GitHub Actions 全部固定到完整 commit SHA 并保留版本注释，`ci.yml` 增加最小权限声明 `contents: read`。
- 新增生产 CycloneDX SBOM 生成 `scripts/generate_sbom.py`：覆盖 Rust 生产依赖与 frontend 生产/开发依赖，纳入 `verify.py --profile audit` 门禁和 release workflow，作为 `sbom.json` 发布资产并在 `SHA256SUMS` 中校验。
- 许可证清单增加 `scripts/generate_licenses.py --check` 一致性门禁，依赖锁文件变化而未重新生成 `docs/licenses.md` 时，audit 会失败。
- Windows 原生手动确认当前设置存储加固的 reparse point/junction 拒绝与跨进程并发保存行为通过；未将未提供的命令输出、环境信息或 artifact 计数写入发布记录。
- 重构 `scripts/security_check.py` 的扫描结果数据流：命中凭据的源行内容不再进入诊断输出，`Finding` 仅携带仓库相对路径、行号和凭据类型标签，并新增防泄露回归测试（`tests/test_security_check.py`），消除 CodeQL `py/clear-text-logging-sensitive-data` 告警。
- TUI 依赖升级：`ratatui` 0.29.0 → 0.30.2（配套 `crossterm` 0.28 → 0.29），lockfile 中传递依赖 `lru` 升至 0.18.4，消除 Dependabot `lru` low 告警（GHSA-rhfx-m35p-ff5j）；Rust 全量验证（含 TUI feature）与 audit 通过。
- 登记 Dependabot `glib 0.18.5` medium 告警（GHSA-wrw7-89jp-8q8g）的限期风险接受（不可达性评估 + 复核期限 2026-12-31），见 `docs/decisions/glib-0.18-soundness-risk.md`。
- 发布完整性强化：Release workflow 新增 `expected_sha` 输入（`publish=true` 必须与演练批准的 commit 一致，防止发布漂移）、发布说明文件改为按 tag 动态选择 `docs/archive/releases/<tag>.md` 且在 validate 阶段校验存在；assemble 阶段生成 `sbom.json` 与 `SHA256SUMS` 后执行统一终验（`verify_release_assets.py --include-metadata`），校验 CycloneDX 格式、SBOM 组件与版本一致性、checksum 覆盖完整性/格式/路径安全与摘要匹配；新增 14 项发布资产校验回归测试。
- 为 Tauri IPC 引入稳定错误协议 `CommandError { code, message }`；Rust 命令返回的错误按资源限制、设置路径/权限、引擎错误分类；前端使用固定安全消息，不向用户或诊断接口泄露原始路径、正文或底层错误。
- 新增前端 `normalizeCommandError()` 与独立测试；新增 Rust 错误映射测试。
- E2E 供应链风险复核：当前 WebdriverIO 9.31.5 与 @wdio/tauri-service 1.3.0 仍解析 `extract-zip@2.0.1`，小版本升级（9.31.5 → 9.31.6）未能覆盖该 advisory；`npm audit fix --force` 仅提供 WebdriverIO 8 降级，属破坏性变更，未采用。维持 `docs/decisions/e2e-audit-policy.json` 的限期风险登记（review_after 2026-10-06），在 WebdriverIO 兼容升级或 provider 替换前按季度复核。

## [0.6.1] - 2026-09-06

### Security

- **隐私默认变更**：`restore_last_input` 默认关闭，用户输入正文不再默认持久化到 `rules.yaml`。所有持久化路径（输入防抖、设置动作、清空反馈）在开关关闭时强制清空 `last_input`；后端 `enforce_input_privacy` 提供同语义兜底（注：真正的 `sanitize_user_settings()` 函数自 M3-1 起引入并内部调用 `enforce_input_privacy`）。
- 新增"清除已保存正文"按钮：关闭恢复开关并立即持久化清空后的正文。
- 新增 `docs/privacy.md` 用户隐私说明文档。

### Maintenance

- 将 `docs/roadmap.md` 中 2026-09 的 Windows 原生复验与收尾历史记录迁入 `docs/archive/validation/windows-2026-09.md`；roadmap 仅保留指向归档的说明。
- 前端 `tsconfig` lib 更新至 ES2022，支持 `Array.prototype.at()`。

## [0.6.0] - 2026-09-05

### Added

- 增加默认关闭的 `spacing.numeric-punctuation` 规则：可选修复小数点、时间/比例冒号、数字分组逗号和数字斜线两侧的异常 ASCII 空格；保留版本号/IP 等连续点号数字链，并通过结构保护跳过 URL、代码和公式。
- 增加默认关闭的 `cleanup.kangxi-radicals` 规则：依据 Unicode 17.0.0 官方 `UnicodeData.txt` 的 214 项兼容分解映射修复康熙部首；不执行全文 NFKC，并通过结构保护跳过 URL、代码和公式。
- 增加默认关闭的 `text.halfwidth-ascii` 规则：仅将可编辑文本中的全角 ASCII 字母和标点映射为半角字符，全角数字继续由 `text.halfwidth-digits` 负责；不处理全角空格、不执行全文 NFKC，并通过结构保护跳过链接、代码、公式和化学式。
- 增加默认关闭的 `cleanup.cjk-internal-space` 保守试实现：仅删除普通可编辑正文中 Han grapheme 之间的单个 ASCII 空格，保留连续空格、制表符、跨行和其他脚本/标点边界；未经真实 PDF/CAJ 语料和人工标注验收，段内软换行仍不处理。
- 增加 GUI 静态帮助入口和首次使用提示；帮助说明高风险清洗规则、结构保护、输出/复制动作及浏览器演示模式边界，首次提示可关闭或直接打开帮助，查看状态仅保存在前端 `localStorage`。

- 设置“规则”列表每条规则增加悬停示例提示（例如“０１ → 01”）；示例由注册表维护并与真实引擎输出经 Rust 测试强制一致，键盘用户可通过规则复选框的辅助描述获知。

### Changed

- 设置弹窗底部设置文件路径仅显示 `rules.yaml`；完整路径通过悬停/聚焦查看，点击可复制到剪贴板，并提供成功/失败反馈。
- 统一“主题”分区“跟随系统 / 浅色 / 深色”三个选项为等宽布局并统一间隔；“简繁转换”标签与其选择框改为明确的纵向分层间距，与其它分区一致。

### Maintenance

- 2026-09-04：PR #24 的 Windows 原生验收已闭环；当前 binary 的主题间距、路径悬停/复制、简繁转换布局、规则示例提示、键盘焦点、窄窗口 Footer、默认/feature 重启恢复及 W3C smoke 均已取得通过证据。GUI DPI 自动矩阵和 GitLab Windows stage 按项目决定跳过。详细记录见 `docs/windows-e2e-runbook.md`。

- 记录 PDF/CAJ 段内软换行与 CJK 内部异常空格 Spike：当前仓库没有真实 PDF/CAJ 原文件或脱敏语料；现仅试实现默认关闭的保守 CJK-Han 单空格子集，未将其标记为真实来源验收通过，段内软换行和多栏顺序仍不处理。详情见 `docs/decisions/pdf-soft-wrap-spike.md`。
- 2026-09-03 复核 E2E 依赖：WebdriverIO 9.31.5、`@wdio/tauri-service` 1.3.0 已是当前直接依赖版本；审计仍报告 13 项 high，根因是 `@puppeteer/browsers@2.13.2` 引入的 `extract-zip@2.0.1`，上游暂无修复版本。未接受跨 major override 或 `npm audit fix --force` 的 WebdriverIO 8 降级，详情见 `docs/decisions/wdio-transitive-dependencies.md`。
- 增加 GUI“复制并清空”显式动作；复制结果仍保留输入/输出，复制并清空仅在剪贴板写入成功后清除内容，复制失败不会误清空，也不引入窗口失焦自动行为。
- 增加 GUI 实时/手动输出模式、自动/左右/上下布局和输入输出 Unicode 字符统计；新增设置字段 `output_mode` 与 `layout_mode`，旧设置缺失时回退为实时输出和自动布局，手动模式保留“立即排版”快捷键。
- 增加首批来源文本清洗规则：可选清理普通文本中的方括号/中文方括号引用角标、连续 ASCII 空格和连续空行；清洗规则默认关闭，并通过 span-aware TextEdit 保护 Markdown 链接、代码、URL 和其他结构。跨行空行清理使用独立的结构边界路径，不参与普通逐行规则循环。
- 为规则注册表增加用户说明、类型和风险元数据，并在 GUI/TUI 规则面板展示；保留 stable key、默认状态、phase、依赖和既有格式化行为不变，README 表格与注册表一致性测试已同步扩展。
- 完成简繁转换 Spike 并接入 `opencc-fmmseg`：以 `simplified-trad-conversion` 可选 feature 提供互斥的 T2S/S2T（MIT、OpenCC 风格词典 + FMM 分词，只改写可编辑区间、保护链接/代码/公式；实测 1 MB `s2t` ≈130 MB/s），默认构建不启用、保持占位；`scripts/generate_licenses.py` 新增 `--features` 参数以纳入可选依赖许可证。决策与语义边界见 `docs/decisions/simplified-trad-conversion-spike.md`。
- 增加自定义字面量替换：扩展 `FormatRequest` 为统一请求模型（有序、仅 active、span 保护前执行），随 `Preset` 模板一并落地；GUI 与 TUI 均支持添加、编辑、启停和删除替换项，并将列表顺序持久化到设置。
- 补齐 GUI 与 TUI 的替换/简繁转换交互回归：覆盖设置恢复、旧字段默认值、持久化、实时重排、TUI 请求面板和快捷键立即排版设置透传。
- 增加真实 GUI E2E 的替换/转换保存与重启恢复用例：默认构建验证 capability=false、设置保存/恢复、替换行为及不可用简繁选择归一化；`simplified-trad-conversion` feature 单独验证 capability=true 与真实双向转换。Windows 默认 embedded、feature embedded 和 W3C smoke 均已取得当前收尾证据；TUI/CLI 共享设置行为已接入。
- 新增 `build:app:simplified-trad` 与 feature 专用 GUI E2E spec，并在当前 Linux/WSL 环境 环境 embedded provider 验证双向真实转换 2/2 通过（`s2t` / `t2s`）；默认 E2E 构建语义保持不变。
- 收敛 Windows 原生验证文档：明确默认 embedded 完整回归、简繁 feature embedded 双向验证、W3C 兼容性 smoke、NTFS ACL 和按需 GUI artifact 的执行顺序；移除已不存在的专项 `:webdriver` 命令引用，并标明 DPI 自动矩阵、GitLab stage 和已完成的 Terminal/TUI 项目状态。
- 修复设置保存状态的旧 Promise 覆盖问题，并增强 E2E 的真实输入事件、格式化请求/结果和失败诊断；Linux/WSL 环境 环境 默认 embedded 设置链路恢复为 3/3，简繁 feature GUI 双向转换为 2/2。Windows 需使用当前修复 binary 重新留证，Unix-only 权限测试已增加平台条件。
- 修复立即设置保存未取消旧输入防抖保存的问题，避免旧的简繁转换快照在 `t2s` 设置之后再次写入；新增保存时序回归和 feature E2E 的实际保存序号/转换值校验。Linux/WSL 环境 环境 默认 embedded 3/3、简繁 feature 2/2 通过；Windows 仍需使用当前 binary 重新留证。
- 增加构建 capability 查询：默认构建明确声明不包含简繁转换能力，GUI 禁用 T2S/S2T 并将不可用选择归一化为 `none`；`simplified-trad-conversion` feature 构建继续启用真实 OpenCC 转换。默认与 feature GUI 回归均覆盖 capability 边界。
- 使用提交 `6687c13` 在隔离 Windows 原生 checkout 刷新 capability 证据：默认 embedded 3/3、简繁 feature embedded 2/2、Windows MSVC TUI 167/167、W3C smoke 2/2（随机 localhost 端口）均通过；所有 runner 均有明确完成数，隔离 checkout 和生成物已清理。
- TUI 新增替换与字符转换请求设置面板（`Ctrl+E`）：支持有序替换项新增/编辑/启停/删除、`from`/`to` 字段切换和 `none`/`t2s`/`s2t` 模式循环；与 GUI 共用 `FormatRequest` 和 `rules.yaml`，默认构建将不可用简繁模式归一化为 `none`，feature 构建保留真实转换。
- 新增三个内置工作流预设：中文文案、PDF 清洗、技术文档。预设通过 `get_presets` 同时提供给 GUI 和 TUI，只展开为统一 `FormatRequest` 的规则选择、替换与转换字段；PDF 预设不解析 PDF 文件本体。
- 新增文本清洗与规范排版工作流决策（`docs/decisions/text-cleaning-workflow.md`），并将产品描述调整为本地优先的中文文本清洗与规范排版工具；更复杂的来源文本清洗和其他转换能力仍属于后续路线图，不代表本版本已经实现。
- 新增设置存储回退（ADR 方案 B，`docs/decisions/settings-storage-policy.md`）：程序目录不可写时自动改用平台应用数据目录（Windows `%APPDATA%\CopyPolish`、Linux/macOS `~/.config/CopyPolish`）保存 `rules.yaml`，主界面提示实际生效位置；便携用户行为不变。新增 6 项存储决策单测（同目录优先、双位置并存、只读回退等）。
- 新增统一本地清理入口 `scripts/clean.py`（白名单删除构建缓存、`e2e/artifacts/` 和 `e2e/settings-*` 临时设置目录，支持 `--dry-run`/`--deep`），并约定测试结果记录后清理本地 artifact、远程仅记录测试结论。
- 新增注册表与 README 规则表一致性自动检查（`src-tauri/tests/readme_registry.rs`），防止 stable key、展示名、分类和默认状态在两份数据间漂移。
- 新增引擎属性回归测试（`src-tauri/tests/properties.rs`，确定性伪随机语料，不引入新依赖）：幂等性、任意规则选择健壮性、emoji grapheme 边界、CRLF/CR 换行还原、保护结构不被改写和 legacy key 归一化幂等。
- 新增 W3C provider 兼容性 smoke（`specs/w3c/smoke.spec.ts`）：session 创建、主窗口发现、1 次真实格式化、1 次设置保存、正常退出与清理。
- 新增贡献指南、架构说明和测试指南。
- 新增项目变更记录。
- 新增独立 WebdriverIO + Tauri embedded provider E2E 工程，覆盖真实启动、Rust IPC 默认排版、全不选恒等和临时设置文件隔离。
- 新增基于 `tauri-plugin-webdriver` 0.2.1 的并行标准 WebDriver E2E provider，复用现有 smoke 并保持原 embedded provider 可回退。2026-09-01 已收敛为兼容性 smoke（`specs/w3c/smoke.spec.ts`），不再与 embedded provider 并行跑完整回归。

### Changed

- TUI 从「实验性」正式定位为 **Beta**：CLI 参数、规则选择和 `rules.yaml` 设置格式保持兼容；终端显示能力（emoji、OSC 52）依赖终端支持，SSH 不在验证范围。
- 重组开发文档、文档导航和后续路线图，明确当前事实、操作手册、计划和历史归档的职责边界。
- 统一 GitHub 分支 CI、GitLab tag 构建和本地验证流程的说明。
- E2E 构建增加 `custom-protocol`、条件 capability 和测试专用 `withGlobalTauri` 配置，生产构建不加载 WebDriver plugin。
- E2E 前端资源使用相对路径，并按 spec 启动独立 WDIO 进程，避免测试间共享 `rules.yaml` 状态。
- 标准 WebDriver provider 使用随机 localhost 端口、独立应用进程和运行 artifact；其前端不加载 `@wdio/tauri-plugin`。2026-09-01 已收敛为兼容性 smoke（`specs/w3c/smoke.spec.ts`），不再与 embedded provider 并行跑完整回归。
- 新增三种损坏 `rules.yaml` / `rules.yaml.bak` fixture 的双 provider 自动化入口，覆盖备份恢复、无备份降级和主备份同时损坏，并验证真实 Rust IPC 仍可用。
- 新增双 provider 设置重启恢复自动化入口，验证同一临时设置目录中的规则选择、最近输入和真实 Rust IPC 输出在第二次启动后恢复。
- 新增 Windows-only NTFS ACL 设置保存失败自动化入口，使用 `icacls.exe` 注入当前用户 deny ACE，并在 `finally` 中恢复权限和清理 fixture；非 Windows 环境显式跳过。
- 统一 embedded 与标准 W3C provider 的 E2E artifact 目录、manifest/result、失败截图、page source 和设置 fixture 收集；manifest 仅记录白名单环境摘要，不写入完整环境变量。2026-09-01 标准 W3C provider 已收敛为兼容性 smoke，不再与 embedded provider 并行跑完整回归。
- 新增 embedded/W3C 受控失败 artifact probe：先验证真实 Rust IPC，再按预期失败，并自动校验失败退出码、截图、page source、日志、manifest、result 和设置 fixture。
- 新增 embedded/W3C GUI 视觉 artifact 入口，采集正常/窄窗口及浅色/深色设置窗口的 screenshot、page source 和状态 metadata；Windows 三档 DPI 仍需原生环境执行。
- 新增 TUI 非交互 transcript artifact 入口，覆盖默认格式化、`--rules none` 恒等、未知规则 warning 和缺失输入文件错误，并保存输入、stdout、stderr、退出码及环境摘要；不替代 Windows Terminal raw-mode/OSC 52 交互。
- 新增 Windows 原生 E2E 留证 Runbook，单独整理 GUI 100%/125%/150% DPI artifact、Windows Terminal 交互 artifact 和 GitLab Windows 可选 E2E stage 的前置条件、执行步骤、失败诊断、清理要求与完成门槛；文档不将尚未接入的 Windows CI stage 误记为已完成。
- 记录并完成 Windows 原生验证：Node 24.19.0、npm 11.17.0、Rust 1.98.0 MSVC、WebView2 Runtime 151.0.4129.107、Windows Terminal 1.24.11911.0、PowerShell 7.6.5；前端 57/57、设置 Rust 测试 16/16、Rust/TUI 148/148 通过，TUI MSVC release/stdin smoke 通过。
- embedded 与标准 W3C WebDriver provider 的真实 WebView2/Rust IPC 普通用例各 3/3、设置重启 write/read 各 1/1、三种损坏设置 fixture 各 3/3、NTFS ACL 各 1/1 通过；统一 artifact、受控失败 probe、GUI 主题/窄窗口 artifact 和 TUI 非交互 transcript 也已验证。Windows GUI/TUI 手动回归和双 provider 稳定性验证均已完成。后续补项已闭环或按项目决策跳过：Windows 三档 DPI 人工验证已完成（自动矩阵决定不执行）、Windows Terminal 交互 artifact 已由用户确认通过、React 19 `act` warning 已由设置控制台 runner 复核为 0 并保留硬件键兼容性说明、GitLab Windows 可选 E2E stage 已决定跳过。2026-09-01 标准 W3C provider 已收敛为兼容性 smoke（`specs/w3c/smoke.spec.ts`），不再与 embedded provider 并行跑完整回归。
- 修复 TUI 规则面板展示顺序、输入区可打印字符误触全局快捷键、bracketed paste 以及最后一个 grapheme 的 Delete/Right 边界；修复后的 Windows Terminal raw-mode、规则排序、`Get-Clipboard` 完整粘贴、新快捷键语义和编辑器边界已完成手动回归。
- 修复 Windows Terminal 自动换行后的多行显示缺陷（WT-TUI-001 额外行绘制/状态栏重叠、WT-TUI-002 光标不可见）：新增与 ratatui 渲染等价的视觉换行布局（`src-tauri/src/tui/wrap.rs`），光标与滚动改按视觉行而非逻辑行计算，并新增 10 项 Rust/UI 回归（含 CJK、emoji grapheme 与 ratatui 渲染等价校验）。Windows MSVC 完整 TUI 测试已增至 158/158 通过；WT-TUI-003（emoji 显示）一并纳入修复范围，WT-TUI-001/002/003 均已在真实 Windows Terminal 中由用户确认复验通过并关闭。
- 2026-09-01 Windows 复验：前端 57/57、TUI 158/158、TUI transcript 4/4、embedded provider 普通 E2E 3/3、重启设置 write/read、三种损坏设置、NTFS ACL、GUI artifact 和受控失败 probe 全部达到预期。100%/125%/150% DPI 人工 GUI 验证已完成；GitLab Windows 可选 E2E stage 已决定跳过（不执行）。标准 W3C provider 已收敛为兼容性 smoke（`specs/w3c/smoke.spec.ts`）。
- 统一桌面 GUI 输出框边框阴影、设置标题间距、恢复按钮、长路径中间省略和主题/快捷键复选框样式；Linux/WSL 环境 环境g 前端测试与构建及 Windows WebView2 下的 DPI、窄窗口和视觉回归均已完成。
- 抽离前端规则目录加载（`useRuleCatalog`）和清空输入反馈（`useClearFeedback`），降低 `App.tsx` 编排复杂度。
- 拆分设置界面为独立分区组件（主题、显示、快捷键、规则、状态 Footer），`SettingsDialog.tsx` 负责编排。
- 抽取设置提醒文案与判定到 `frontend/src/lib/settingsLoadNotices.ts`，主界面与设置 Footer 共用，消除重复并精简 `App.tsx`。
- 将前端业务 hook 编排集中到 `frontend/src/hooks/useAppController.ts`，使 `App.tsx` 仅负责页面渲染和组件组合；不引入全局状态库。
- 浏览器预览增加醒目的「演示模式」标识，明确其最小化 fallback 不代表桌面版 Rust 引擎的完整行为。
- 新增 `useAppController` 独立编排契约测试，覆盖设置恢复、清空后的空输入保存、输入格式化/保存调度连接和浏览器演示模式。
- 修复 E2E 测试链的 `serialize-javascript` 和 `deepmerge-ts` 高危告警：分别通过 npm `overrides` 固定到 `7.1.1` 和 `8.0.2`，保留 WebdriverIO 9/Mocha 10；干净安装、E2E 类型检查、运行时导入和依赖审计均通过。审计告警由 16 项降为 13 项 high，剩余告警属于其他 WebdriverIO/浏览器工具传递依赖，记录见 `docs/decisions/wdio-transitive-dependencies.md`。
- 统一 E2E runner 的临时设置目录清理：通用 embedded、W3C smoke 和损坏设置入口在子进程异常或失败时也会执行 `finally`，调试保留设置的显式例外保持不变。
- 重新生成第三方许可证清单：改为以 `frontend/package-lock.json` 的完整 `packages` 条目为准，并写入生成日期；当前 Rust 431 条、npm 294 条，许可证字段缺失 0 条。
- 新增真实文档语料回归集 `src-tauri/tests/fixtures/real-world-corpus.yaml`，覆盖产品文案、技术文档、README、HTML/LaTeX、单位/化学式、emoji、未闭合结构和 CRLF。
- 扩展有限单位词典以覆盖真实技术语料中的二进制容量（`KiB/MiB/GiB/TiB`）和比特速率（`bps/kbps/Mbps/Gbps/Tbps`），并保留 `bit/bytes` 普通单词反例。
- 完成 Placeholder 重构设计 Spike：基于 1 MB 分阶段性能基线和真实语料兼容性评估，暂不进行大规模重构，继续采用“TextEdit + 受控 placeholder”的混合管线；决策与重新评估条件见 `docs/decisions/placeholder-migration.md`。
- 优化 Markdown 行内代码扫描，降低大量反引号文本的重复查找开销，并保持多长度 delimiter 与未闭合 delimiter 行为。
- 优化结构 span 仲裁，减少复杂 Markdown/LaTeX 文本中的 O(n²) 重叠检查开销，并保持优先级与嵌套结构语义。
- 缩小可编辑规则阶段的保护预扫描范围，仅扫描不透明结构与化学式，减少重复语义扫描开销并保持保护边界。
- 优化专有名词规则的批量替换，减少重复全文遍历，并保持相邻词、前缀词和 ASCII 单词边界语义。
- 优化中英文/中文数字空格规则，改用流式 Unicode 判定单位遍历，减少中间数组分配并保持 Grapheme 边界语义。
- 优化 HTML block 结束标签查找，减少大小写不敏感扫描中的无效窗口比较，并保持 UTF-8 内容与跨行保护语义。
- 合并 LaTeX `\(...\)` / `\[...\]` 定界符扫描，减少重复全文遍历并保持混合定界符和未闭合保护行为。
- 合并普通 Markdown 链接与引用式链接的候选扫描，减少重复全文遍历并保持图片链接、嵌套目标和引用式链接边界语义。
- 优化美元数学候选扫描，避免对连续反斜杠进行重复回扫，并保持奇偶转义、单/双美元和跨行边界语义。
- 合并 URL 与邮箱候选扫描，减少一次全文遍历，并保持 URL 优先、邮箱边界和大小写语义。
- 优化表格分隔线扫描，避免为每个候选行创建临时单元格数组，并保持对齐标记与合法性边界。


- 新增 GUI DPI 自动 artifact 采集与矩阵校验、设置快捷键控制台检查和 Windows Terminal TUI artifact 准备器。GUI DPI 自动矩阵随后按项目决定跳过（不执行，三档人工验证保留）；设置控制台 spec 1/1 且无 React `act` warning（EdgeDriver 逗号键码使用 UI 回退，硬件级快捷键保留兼容性说明）；Windows Terminal TUI 完整交互 artifact 已由用户在真实 Windows Terminal 中确认通过（raw-mode、跨行编辑、emoji、规则面板、bracketed paste、OSC 52、保存/重启和终端清理），WT-TUI-001/002/003 已关闭；早期普通命令会话运行完整 Terminal artifact 因缺少 `WT_SESSION` 被安全阻止，属历史记录。2026-09-01 标准 W3C provider 已收敛为兼容性 smoke（`specs/w3c/smoke.spec.ts`）。

### Removed

- 移除 GUI DPI 自动矩阵脚本与命令（`run-gui-dpi-pair.ts`、`validate-gui-dpi-matrix.ts`、`test:gui-dpi*`）：项目维持「DPI 采用发布前人工检查」决策；GUI 视觉 artifact 入口保留。
- 移除已失效的 VS Code `reference` Python 分析路径配置。
- 移除 `package.json` 中各 `:webdriver` 专项脚本（`test:corrupt-settings:webdriver`、`test:restart-settings:webdriver`、`test:acl-settings:webdriver`、`test:artifact-probe:webdriver`、`test:gui-visual-artifacts:webdriver`、`test:settings-shortcut-console:webdriver`）：标准 W3C provider 已收敛为兼容性 smoke，不再与 embedded provider 并行跑完整回归。

## [0.5.0] - 2026-08-28

### Added

- 完成 CopyPolish 0.5.0 正式发布基线。
- 提供 Tauri 2 + React 桌面界面、Rust 排版引擎和实验性 Ratatui TUI。
- 支持规则开关、主题、字体、字号、界面缩放、快捷键和用户设置持久化。
- 支持 Markdown、LaTeX、URL、邮箱、化学式和 Unicode grapheme 边界保护。

### Changed

- 排版规则由 Rust 注册表统一管理，并使用稳定机器 key。
- 格式化生产流程收敛到 span-aware TextEdit 管线。
- 发布流程采用本地或 GitLab 构建、人工校验和 GitHub Release 发布。

### Security

- 使用 SOPS/age 管理发布相关凭据，并加入明文凭据扫描和发布前安全检查。
