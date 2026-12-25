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

- `v0.7.0` 已于 **2026-12-21** 正式发布（tag `v0.7.0` 指向 `master` 合并提交 `fc57e4e`），发布说明见 [archive/releases/v0.7.0.md](archive/releases/v0.7.0.md)。
- span-aware 混合管线、25 条注册表规则、统一 `FormatRequest`（规则选择、自定义字面量/正则替换、互斥简繁转换与内置/自定义预设）、差异高亮与命中统计、CLI `--check`/`--diff`/`--stats`/`--in-place` 批处理、显式全局热键与系统托盘均已落地；`simplified-trad-conversion` 默认启用（保留 `--no-default-features` 裁剪构建），TUI 已正式脱离 Beta。
- `v0.7.0` 周期已完成的主线里程碑（M1–M3）、历史 PR 评估与预发布准备记录已归档至 [archive/release-plans/v0.7.0-roadmap.md](archive/release-plans/v0.7.0-roadmap.md)。

## `v0.8.0` 分阶段实现计划

### 阶段 0：基线与门禁（P0）

- [x] 同步 `master` → `dev`（对齐 `v0.7.0` 合并历史，保留正常 merge commit）；
- [x] 将开发基线版本提升至 `0.8.0-dev.1`（同步 `frontend/package.json`、`frontend/package-lock.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 并通过 `check_version.py` 校验）；
- [x] 在 `scripts/verify.py` 中增加 `docs/decisions/e2e-audit-policy.json` 的 `review_after` 到期拦截，避免过期风险登记静默通过 `--profile audit`（补充 `tests/test_verify_audit_policy.py`）；
- [x] 补齐 `cargo check --manifest-path src-tauri/Cargo.toml --features e2e-wdio` 验证覆盖（纳入 `--profile rust`），消除可选 E2E Rust 插件编译盲区。

### 阶段 1：依赖债清零（P0）

- [x] 协同升级 Rust `tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` 至 `2.0.0` 稳定版，以及 `/e2e`（与前端 devDependency）WebdriverIO 10.2.0 + `@wdio/tauri-service` / `@wdio/tauri-plugin` `2.0.0`，同步升级 Node 基线至 `24.24.0`（`engines.node: >=24.22.1 <25`）并清理 `e2e/package.json` 全部 8 条历史 `overrides`；
- [x] 清空 [decisions/e2e-audit-policy.json](decisions/e2e-audit-policy.json) 中 WebdriverIO 9 遗留的 `extract-zip`、`basic-ftp` 与旧 `glob` 豁免（同步修复前端 `parse5` 高危告警），更新 [decisions/wdio-transitive-dependencies.md](decisions/wdio-transitive-dependencies.md)（登记上游 `cheerio@1.2.0` / `mocha` 新跨 major 阻塞项，`review_after: 2027-03-31`）并刷新 [licenses.md](licenses.md) 与通过 SBOM 生成校验；
- [x] 整合低风险 Dependabot patch/minor 更新（保留 `similar` 2→3 跨 major 单独评估），确保 `--profile audit`、`--profile rust`、`--profile frontend`、`--profile checks` 与 `npm run typecheck --prefix e2e` 全绿（合并后关闭被覆盖的 Dependabot PR）。

### 阶段 2：引擎扩展与结构拆分（P1）

- [x] **2A 地区简繁转换扩展**：基于已内置的 `opencc-fmmseg`（零额外依赖、零许可证与二进制体积增量）扩展地区词转换模式（`s2twp`、`tw2sp`、`s2hk`），补齐 `docs/decisions/` ADR、结构保护单测、GUI/TUI 选择器适配与 `--no-default-features` 降级测试；
- [x] **2B `spans.rs` 零行为变更拆分**：将超 1,000 行的 `src-tauri/src/engine/spans.rs`（当前 1,214 行）按语法域拆分为 `src-tauri/src/engine/spans/` 子模块（`mod.rs` / `markdown.rs` / `math_latex.rs` / `semantic.rs` / `arbitrate.rs` / `tests.rs`，各文件均 ≤ 1,000 行），保持全部既有单测、属性测试与性能门禁无回退。

### 阶段 3：桌面 GUI 与托盘体验（P1）

- [x] **3A 预设快捷切换与托盘同步**：在主界面工具栏与系统托盘菜单（Tauri 2 `SubmenuBuilder` + `CheckMenuItem`）增加预设快捷切换，并通过后端单向广播事件保持前后端状态同步，避免触发重复持久化落盘；
- [x] **3B 预设导入导出与轻量撤销栈**：支持自定义预设 JSON 片段导入导出（复用既有名称/正则/大小上限校验，同名跳过不覆盖）；为主界面编辑区增加纯内存轻量撤销栈（仅驻留内存，绝不落盘，不劫持原生 `Ctrl/Cmd+Z`）；
- [x] **3C 显式文件导入/导出与前端热点拆分**：基于 `tauri-plugin-dialog` 提供显式「打开文本文件 / 导出排版结果」动作（规避 Windows WebView2 `dragDropEnabled` 冲突，维持纯文本定位）；同步拆分前端热点文件（`frontend/src/lib/tauri.ts`、`frontend/src/hooks/useAppController.ts`、`frontend/src/hooks/useSettingsActions.ts`）以维持清晰职责与可维护性。

### 阶段 4：CLI 对等与开发者生态（P1）

- [x] **4A CLI 能力对等补齐**：为 `copypolish-tui` 非交互模式补齐 `--config <路径>`、`--conversion <none|t2s|s2t|s2twp|tw2sp|s2hk>`、`--list-rules` / `--list-presets`、`--clipboard` 及 `--preset` 完整展开（含自定义替换与简繁转换），明确并测试 `FormatRequest` 优先级链（显式参数 > `--preset` > 配置文件 > 默认）与冲突退出码（`2`）；
- [x] **4B 开发者生态集成**：新增根目录 `.pre-commit-hooks.yaml` 与 [integrations.md](integrations.md)（覆盖 GitHub Actions / GitLab CI、pre-commit、VS Code 外部工具与 Obsidian 社区工作流集成指南）。

### 阶段 5：集中 Windows 原生验收与发布（P2）

- [x] **单次集中 Windows 原生验收窗口**：已完成（2026-12-24 至 2026-12-25，基线 `origin/dev` `faca924`；覆盖 WebdriverIO 10 embedded 6/6 与 W3C smoke 2/2、CLI `--config`/`--conversion`/`--list-*`/`--clipboard` 14/14，以及 M1–M4 地区简繁转换、托盘预设子菜单与状态同步、预设 JSON 导入导出与内存撤销栈、原生文件对话框人工复核），完整结论已记录至 [validation/windows.md](validation/windows.md) §5.6；
- [ ] **发布演练与 GA**：执行 `release.yml`（`publish=false`）演练与统一资产校验 → 维护者审阅确认 → 推广 `dev` → `master` 并发布 `v0.8.0` GA；
- [ ] **后续评估（v0.8.0 之后）**：评估 `winget-releaser` / Scoop 包管理器分发、macOS 原生构建与签名可行性，以及纯 opt-in 的 `tauri-plugin-updater` 检查机制（不默认后台联网）。

## Deferred：PDF / 学术来源文本清洗（2026-12-19 起推迟）

- **推迟原因**：尚无许可或可脱敏的真实 PDF/CAJ/Zotero 语料来源，主线优先转向可交付的通用文本清洗与工作流能力。
- **重启条件**：取得 ≥20 条可脱敏真实语料并具备人工标注资源后，再重启正式验收与 Go/No-Go 评估。
- **保留资产**：`cleanup.cjk-internal-space` 保守试实现继续保留（默认关闭不变）；[source-corpus-spec.md](source-corpus-spec.md)、`scripts/evaluate_corpus.py`、`pdf-cleaning` 预设及 [validation/windows.md](validation/windows.md) 中的 `WIN-MANUAL-003` 按需验收项均保留，不删除、不回滚。

- [ ] **Deferred**：增加结构感知的 PDF 段内软换行修复与多栏顺序处理，并完成 `cleanup.cjk-internal-space` 正式验收（当前仅保留保守试实现、默认关闭）。
- [ ] **Deferred**：收集至少 20 条真实脱敏 PDF/CAJ/Zotero 语料（覆盖单栏/多栏/表格/公式），放入 `src-tauri/tests/fixtures/corpus-local/`（不提交仓库）。
- [ ] **Deferred**：基于真实语料完成 `cleanup.cjk-internal-space` 的正式验收，误改率 < 2%。
- [ ] **Deferred**：根据语料结果决定是否进入段内软换行实现（Go/No-Go 决策）。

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

- `v0.8.0` 发布候选说明：[archive/releases/v0.8.0.md](archive/releases/v0.8.0.md)；
- `v0.7.0` 周期已完成计划、开放 PR 评估与预发布准备记录：[archive/release-plans/v0.7.0-roadmap.md](archive/release-plans/v0.7.0-roadmap.md)；
- `v0.7.0` 正式发布说明：[archive/releases/v0.7.0.md](archive/releases/v0.7.0.md)；
- `v0.6.2` 维护与发布记录：[archive/releases/v0.6.2.md](archive/releases/v0.6.2.md)；
- 2026-09 Windows 原生复验历史快照：[archive/validation/windows-2026-09.md](archive/validation/windows-2026-09.md)；
- 当前 Windows 验证队列与执行记录：[validation/windows.md](validation/windows.md) 与 [windows-e2e-runbook.md](windows-e2e-runbook.md)。
