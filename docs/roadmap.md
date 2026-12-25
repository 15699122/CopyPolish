# CopyPolish 后续开发计划

本文只跟踪尚未完成的工作。当前实现见 [architecture.md](architecture.md) 和 [development.md](development.md)，测试策略见 [testing.md](testing.md)，发布操作见 [release/manual-release.md](release/manual-release.md)，历史计划与验证记录见 [archive/](archive/)。

## 规划原则

1. 正确性和结构保护优先于新增规则；
2. 先建立可观测基线和回归测试，再替换实现；
3. 默认不改写可能影响语义的 Unicode 表示；
4. 维持纯文本清洗与排版定位（不解析 PDF/DOCX 二进制、不引入 AI 或默认后台联网、GUI/TUI/CLI 共享同一 Rust 引擎与 `rules.yaml`）；
5. 遵守单文件 `MAX_SOURCE_FILE_LINES = 1000` 拆分基线，保持模块边界清晰；
6. 每个里程碑同时包含实现、测试、文档和可复现验证，Windows 原生验收按「批量开发、集中验证」原则执行。

## 当前基线

- `v0.8.0` 已于 **2026-12-25** 正式发布（tag `v0.8.0` 指向 `master` 合并提交 `24c7a41`），发布说明见 [archive/releases/v0.8.0.md](archive/releases/v0.8.0.md)。
- 当前已交付能力涵盖：span-aware 混合管线（`spans/` 模块化拆分）、25 条注册表规则、统一 `FormatRequest`、地区简繁转换（`none` / `t2s` / `s2t` / `s2twp` / `tw2sp` / `s2hk`，默认启用且保留 `--no-default-features` 裁剪构建）、差异高亮与命中统计、主工具栏与系统托盘预设快捷切换与同步、自定义预设 JSON 导入导出与纯内存轻量撤销栈、基于 `tauri-plugin-dialog` 的显式纯文本文件导入/导出、CLI 全参数对等（`--config` / `--conversion` / `--list-rules` / `--list-presets` / `--clipboard` / `--check` / `--diff` / `--stats` / `--in-place`）、`.pre-commit-hooks.yaml` 与 [integrations.md](integrations.md)，以及 WebdriverIO 10 + `tauri-plugin-wdio 2.0.0` E2E 工具链。
- `v0.8.0` 周期已完成的阶段 0–5 计划与验收记录已归档至 [archive/release-plans/v0.8.0-roadmap.md](archive/release-plans/v0.8.0-roadmap.md)；`v0.7.0` 归档见 [archive/release-plans/v0.7.0-roadmap.md](archive/release-plans/v0.7.0-roadmap.md)。

## `v0.9.0` 分阶段实现计划

### 阶段 0：基线推进（P0）

- [x] 将 `dev` 开发基线版本推进至 `0.9.0-dev.1`（同步 `frontend/package.json`、`frontend/package-lock.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 并通过 `scripts/check_version.py` 与 `verify.py --profile checks` 校验）。

### 阶段 1：纯 CLI 轻量二进制解耦（P1）

- [x] 采用 **方案 B-lite** 拆出独立 `copypolish` CLI 二进制：在同一 `src-tauri` crate 内新增 `desktop` default feature 门控 `tauri` / `tauri-build` 及桌面模块，抽离纯 Rust `src/cli/`、`src/shared_config.rs`、`src/clipboard.rs`，实现不依赖 `tui`（`ratatui` / `crossterm` / `unicode-width`）且不编译 `tauri` / GTK / WebKitGTK 的轻量纯 CLI 二进制；
- [x] 保持 `copypolish-tui` 的交互式终端界面与非交互 CLI 参数/退出码行为 100% 向后兼容；
- [x] 同步将 `CopyPolish-cli-windows-x64.7z` 与 `CopyPolish-cli-linux-x86_64.7z` 纳入 `release.yml`、`scripts/build_release_local.{sh,ps1}` 与 `scripts/verify_release_assets.py`（发布资产 9 → 11 项，保留 `CopyPolish-tui-*` 不变）；
- [x] 补齐独立 `copypolish` 二进制的集成测试、构建验证与文档同步（`README.md`、`docs/architecture.md`、`docs/integrations.md`、`.pre-commit-hooks.yaml`）。

### 阶段 2：桌面端窗口文件拖拽载入（P1）

- [x] 在确认前端无 HTML5 内部拖拽冲突的前提下，启用 Tauri 原生文件拖放（`dragDropEnabled: true`）；
- [x] 在 Rust 侧直接处理 `WindowEvent::DragDrop` 并复用 `src-tauri/src/file_io.rs` 安全边界（单文件校验、2 MiB + TOCTOU 上限、严格 UTF-8、拒绝符号链接/Windows reparse point，拒绝多文件与目录拖入），向前端广播已校验的文本内容与状态事件，绝不向前端暴露任意路径读取命令；
- [x] 前端接收拖放内容后自动将旧输入压入纯内存撤销栈并更新编辑器与提示反馈（含拖拽悬停态轻量视觉反馈），补齐 Rust 单测与 Vitest 单测。

### 阶段 3：集中 Windows 原生验收与发布（P2）

- [x] **单次集中 Windows 原生验收窗口**：验证独立 `copypolish.exe` CLI / `--clipboard` 真实剪贴板回归与 `copypolish-tui.exe` 兼容性，以及桌面窗口真实文件拖放与异常文件（多文件、目录、超 2 MiB、非 UTF-8、NTFS junction）拦截，结果记录至 [validation/windows.md](validation/windows.md)；
- [ ] **发布演练与 GA**：执行 `release.yml`（`publish=false`）演练与统一资产校验 → 维护者审阅确认 → 推广 `dev` → `master` 并发布 `v0.9.0` GA。

## Deferred：PDF / 学术来源文本清洗（2026-12-19 起推迟）

- **推迟原因**：尚无许可或可脱敏的真实 PDF/CAJ/Zotero 语料来源，主线优先转向可交付的通用文本清洗与工作流能力。
- **重启条件**：取得 ≥20 条可脱敏真实语料并具备人工标注资源后，再重启正式验收与 Go/No-Go 评估。
- **保留资产**：`cleanup.cjk-internal-space` 保守试实现继续保留（默认关闭不变）；[source-corpus-spec.md](source-corpus-spec.md)、`scripts/evaluate_corpus.py`、`pdf-cleaning` 预设及 [validation/windows.md](validation/windows.md) 中的 `WIN-MANUAL-003` 按需验收项均保留，不删除、不回滚。

- [ ] **Deferred**：增加结构感知的 PDF 段内软换行修复与多栏顺序处理，并完成 `cleanup.cjk-internal-space` 正式验收（当前仅保留保守试实现、默认关闭）。
- [ ] **Deferred**：收集至少 20 条真实脱敏 PDF/CAJ/Zotero 语料（覆盖单栏/多栏/表格/公式），放入 `src-tauri/tests/fixtures/corpus-local/`（不提交仓库）。
- [ ] **Deferred**：基于真实语料完成 `cleanup.cjk-internal-space` 的正式验收，误改率 < 2%。
- [ ] **Deferred**：根据语料结果决定是否进入段内软换行实现（Go/No-Go 决策）。

## Deferred：新保护区间语法与其余 OpenCC 地区变体（2026-12-25 起推迟）

- **推迟原因**：`v0.9.0` 主线聚焦轻量纯 CLI 解耦与桌面窗口原生文件拖放；新增保护区间语法与低频地区转换变体暂不引入额外解析复杂度与维护面。
- **推迟范围**：
  - [ ] **Deferred**：新增结构保护区间语法支持，包括 Obsidian `[[双链]]`、TOML frontmatter（`+++`）、Markdown 脚注 / Callout 块以及 Typst 公式；
  - [ ] **Deferred**：扩展其余 OpenCC 地区转换变体（如 `hk2s`、`s2tw`、`tw2s` 等）及对应的 GUI/TUI/CLI 选项与回归语料。

## 规则扩展准入

每条新规则必须同时具备：

1. `registry.rs` 中的稳定 key、展示名、默认状态和 legacy 策略；
2. 纯函数实现及明确执行阶段/依赖；
3. 单规则、组合、保护层和幂等性测试；
4. 争议性和默认开关说明；
5. README 规则表同步；
6. 设置迁移、TUI 和前端动态元数据兼容验证；
7. `CHANGELOG.md` 中的用户可见变化说明。

每完成一项，只更新本文件的待办状态；若架构、命令或流程发生变化，再同步更新对应权威文档和 `CHANGELOG.md`。

## 历史计划与验证记录

- `v0.9.0` 正式发布说明（发布候选）：[archive/releases/v0.9.0.md](archive/releases/v0.9.0.md)；
- `v0.8.0` 周期已完成计划与验收记录：[archive/release-plans/v0.8.0-roadmap.md](archive/release-plans/v0.8.0-roadmap.md)；
- `v0.8.0` 正式发布说明：[archive/releases/v0.8.0.md](archive/releases/v0.8.0.md)；
- `v0.7.0` 周期已完成计划、开放 PR 评估与预发布准备记录：[archive/release-plans/v0.7.0-roadmap.md](archive/release-plans/v0.7.0-roadmap.md)；
- `v0.7.0` 正式发布说明：[archive/releases/v0.7.0.md](archive/releases/v0.7.0.md)；
- `v0.6.2` 维护与发布记录：[archive/releases/v0.6.2.md](archive/releases/v0.6.2.md)；
- 2026-09 Windows 原生复验历史快照：[archive/validation/windows-2026-09.md](archive/validation/windows-2026-09.md)；
- 当前 Windows 验证队列与执行记录：[validation/windows.md](validation/windows.md) 与 [windows-e2e-runbook.md](windows-e2e-runbook.md)。
