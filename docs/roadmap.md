# CopyPolish 后续开发计划

本文只跟踪尚未完成的工作。当前实现见 [architecture.md](architecture.md) 和 [development.md](development.md)，测试策略见 [testing.md](testing.md)，发布操作见 [release/manual-release.md](release/manual-release.md)，历史计划与验证记录见 [archive/](archive/)。

## 规划原则

1. 正确性和结构保护优先于新增规则；
2. 先建立可观测基线和回归测试，再替换实现；
3. 默认不改写可能影响语义的 Unicode 表示；
4. 大型依赖和跨平台能力先做独立 Spike；
5. 每个里程碑同时包含实现、测试、文档和可复现验证。

## 当前基线

span-aware 混合管线、规则注册表、阶段依赖、结构/语义 span 和 UTF-8 安全 TextEdit 已落地；桌面 GUI 与 TUI 共用 Rust 引擎和 `rules.yaml`。Windows 原生验证（E2E、设置损坏/ACL、GUI DPI 人工三档、Windows Terminal TUI 交互）均已完成或按项目决策跳过；默认构建重启 spec 已按 capability=false 语义修正并完成验证，记录见 [windows-e2e-runbook.md](windows-e2e-runbook.md) 与归档。标准 W3C provider 已于 2026-09-01 收敛为兼容性 smoke（`specs/w3c/smoke.spec.ts`），不再与 embedded provider 并行跑完整回归。

## 后续主线里程碑（M1–M3）

### M1：不可见字符清理 + 改动高亮与命中统计（已完成实施，Windows 验收见 Q10）

- [x] M1-A 新增 `cleanup.invisible-chars`（默认关闭，清理零宽/不可见噪声，严格保护 emoji ZWJ 序列、波斯语/天城文连接符及代码/URL/公式，不碰 NBSP），满足规则扩展 7 条准入；
- [x] M1-A 新增 `cleanup.nbsp-to-space`（默认关闭，将 `U+00A0` / `U+202F` / `U+2007` 不可断空格归一为普通 ASCII 空格），满足规则扩展 7 条准入；
- [x] M1-A 将 `cleanup.invisible-chars` 与 `cleanup.nbsp-to-space` 纳入 `pdf-cleaning` 预设，并在 `CHANGELOG.md` 明确说明该预设行为变更；
- [x] M1-B 引擎接入 `similar`（纯 Rust / Apache-2.0，带超时与大文本降级保护），新增 `format_text_detailed`：`rule_hits` 按规则命中计数 + 结构化 diff 片段，`format_text` 行为与签名不变；
- [x] M1-B Tauri 新增 `format_text_detailed` command，`frontend/src/lib/tauri.ts` 封装与浏览器演示模式降级；
- [x] M1-B GUI 结果区「高亮差异」开关（偏好仅存前端 `localStorage`，不改动 `rules.yaml` schema）与命中摘要；复制 / 复制并清空仍为纯文本；
- [x] M1-B TUI 状态栏最小命中摘要；
- [x] M1 Windows 验证项（WebView2 高亮渲染、DPI 缩放、剪贴板纯文本复验与 TUI 状态栏摘要）已于 2026-12-19 执行：剪贴板纯文本确认通过，手动模式下「高亮差异」未明显显示（`Q10` 标记 `WINDOWS_FAIL` 待后续修复），见 [validation/windows.md](validation/windows.md) §5.3。

### M2：CLI 校验与批处理（已完成实施与 Windows 原生验收）

- [x] `--check`：不写输出，结果与输入不同则退出码 1（参数/IO/运行时错误退出码 2，CI / pre-commit 友好），stderr 打印命中摘要；
- [x] `--diff`：输出 unified diff（复用 M1 引擎 `similar` diff 与长度/超时保护，不另写算法）；
- [x] `--stats`（支持 `text` / `json` 及 `--stats=json` / `--stats-format`）：输出 `rule_hits`（无正文且无 `--diff` 时写 stdout，否则写 stderr）；
- [x] 批处理：多个 `--input` / 位置参数 / 目录遍历（默认白名单扩展名 + `--ext` 覆盖，跳过隐藏目录/构建目录/二进制）+ `--in-place`（原子写入、无改动不改 mtime、拒绝符号链接与 Windows reparse point），汇总退出码；
- [x] Windows：路径 / 编码 / CRLF / 符号链接与 junction / 退出码验证已于 2026-12-19 原生验收通过（`Q11`：`WINDOWS_PASS`），见 [validation/windows.md](validation/windows.md) §5.3。

### M3：工作流扩展与正式化

- [x] M3-1A 自定义预设（`user_presets` 可选字段、`enabled` 快照、名称 1–32 字符与软上限 20、软归一化 `sanitize_user_settings()`、GUI/TUI/CLI 完整展开、演示模式只读禁用）；
- [x] M3-1B 可选 Regex 替换（显式 `is_regex` 开关、Rust `regex` 线性时间与 `RegexBuilder` 上限、`$1`/`${name}`/`$$` 模板校验、严格报错 + `validate_replacements` 行内提示、保存侧 2 MiB 上限）；
- [x] M3-1C 安全控制符清洗规则（拆分为默认关闭的 `cleanup.bidi-controls` 与 `cleanup.control-chars`，前者行级 RTL 守卫、后者 VT/FF/NEL 转空格并纳入 `pdf-cleaning`，规则总数 23 → 25）；
- [ ] M3 后续候选：JSON 导入导出（暂不引入文件对话框依赖，`rules.yaml` 可直接备份）；
- [x] M3-2 显式全局热键 + 系统托盘剪贴板排版（默认全部关闭纯 opt-in；后端直连纯文本 `arboard 3.6` + `tauri` `tray-icon` + `tauri-plugin-global-shortcut 2.4.1`，0 残留 `glib 0.18.5`；1 MiB 保护、空/非文本/无改动不回写、Linux Wayland 优雅降级、托盘 Tooltip + 窗口 Event Toast 双通道反馈；Windows 原生验收登记为 `Q13`）；
- [x] M3-3A 简繁转换默认启用（`default = ["simplified-trad-conversion"]`，保留 `--no-default-features` 裁剪构建与 capability 运行时守卫；`verify.py --profile feature` 反转为校验 `--no-default-features` + `tui`；同步刷新 `docs/licenses.md` / SBOM 与 E2E capability 分支）；
- [x] M3-3B TUI 脱离 Beta（新增零依赖 `src-tauri/src/tui/win_input.rs` 通过 `ReadConsoleInputW` 成对解码 UTF-16 代理对并聚合粘贴批次，`clipboard.rs` 增加 `OpenClipboard` 有界重试；Windows Terminal 2026-12-21 人工实测粘贴 `🙂🚀`、`Win+.` emoji、`Tab`+`c` 复制往返与默认 `s2t` 转换全部 `PASS`）。

## Deferred：PDF / 学术来源文本清洗（2026-12-19 起推迟）

- **推迟原因**：尚无许可或可脱敏的真实 PDF/CAJ/Zotero 语料来源，主线优先转向可交付的通用文本清洗与改动可观测性（M1–M3）。
- **重启条件**：取得 ≥20 条可脱敏真实语料并具备人工标注资源后，再重启正式验收与 Go/No-Go 评估。
- **保留资产**：`cleanup.cjk-internal-space` 保守试实现继续保留（默认关闭不变）；[source-corpus-spec.md](source-corpus-spec.md)、`scripts/evaluate_corpus.py`、`pdf-cleaning` 预设及 [validation/windows.md](validation/windows.md) 中的 `WIN-MANUAL-003` 按需验收项均保留，不删除、不回滚。

- [ ] **Deferred**：增加结构感知的 PDF 段内软换行修复与多栏顺序处理，并完成 `cleanup.cjk-internal-space` 正式验收（当前仅保留保守试实现、默认关闭）。
- [ ] **Deferred**：收集至少 20 条真实脱敏 PDF/CAJ/Zotero 语料（覆盖单栏/多栏/表格/公式），放入 `src-tauri/tests/fixtures/corpus-local/`（不提交仓库）。
- [ ] **Deferred**：基于真实语料完成 `cleanup.cjk-internal-space` 的正式验收，误改率 < 2%。
- [ ] **Deferred**：根据语料结果决定是否进入段内软换行实现（Go/No-Go 决策）。

## 版本与维护历史

- v0.6.2 是隐私、安全、依赖和供应链维护版本，已于 **2026-09-07** 正式发布，tag 指向 `master` 的 `0.6.2` commit。当前开发基线已提升为 `0.7.0-dev.1`。
- 详细维护阶段、发布门槛、Windows 原生验收步骤与已完成的验证记录见：
  - [archive/releases/v0.6.2.md](archive/releases/v0.6.2.md)
  - [archive/validation/windows-2026-09.md](archive/validation/windows-2026-09.md)
  - [release/manual-release.md](release/manual-release.md)
  - [windows-e2e-runbook.md](windows-e2e-runbook.md)

## P0：仓库卫生与事实来源收敛

- [x] 增加统一的安全清理入口（`scripts/clean.py`，白名单删除 `src-tauri/target/`、`frontend/dist/`、`src-tauri/gen/`、`scripts/__pycache__/`、`e2e/artifacts/` 与 `e2e/settings-*`，支持 `--dry-run`/`--deep`）；
- [x] 将「测试后清理本地 artifact、远程仅记录测试结论」写入 `docs/development.md` 与 `CONTRIBUTING.md`；
- [x] 推送前复核未推送提交不含截图、日志、临时设置或 artifact 路径（2026-09-01 复核：`origin/dev..HEAD` 全部为源码/文档，无二进制、日志或设置文件）。

## P0：依赖与安全维护

- [x] 运行当前依赖审计（`verify.py --profile audit` 口径）：frontend 生产依赖 0 漏洞；e2e 测试链在 2026-09-01 复核后报告 13 项 high，涉及 `@wdio`、`puppeteer`、`extract-zip` 等传递依赖；Cargo 0 漏洞、20 项允许的 unsound 警告（`lru` 等传递依赖）；
- [x] 修复 e2e 测试链 `serialize-javascript` 高危告警：在 `e2e/package.json` 增加 npm `overrides` 固定到 `7.1.1`，保留 WebdriverIO 9/Mocha 10；`npm ci`、类型检查和审计验证通过，决策记录见 [decisions/wdio-serialize-javascript.md](decisions/wdio-serialize-javascript.md)。
- [x] 修复 E2E 传递依赖 `deepmerge-ts` high 告警：在 `e2e/package.json` 增加 override 固定到 `8.0.2`，保留 WebdriverIO 9；干净安装、动态导入、类型检查和审计验证通过，记录见 [decisions/wdio-transitive-dependencies.md](decisions/wdio-transitive-dependencies.md)。
- [x] 处置 Dependabot `lru` low 告警（GHSA-rhfx-m35p-ff5j）：随 ratatui 0.29.0 → 0.30.2（配套 crossterm 0.28 → 0.29）升级消除，lockfile 中 `lru` 已达 0.18.4（≥0.16.3 修复版）；Rust 全量验证（含 TUI feature clippy/test/build 与性能门禁）与 audit 通过。Windows Terminal 原生 TUI 交互回归仍需在发布演练时按既有 Runbook 复验。
- [x] 处置 Dependabot `glib` medium 告警（GHSA-wrw7-89jp-8q8g）：已于 2026-12-18 通过 `tauri 2.13.1`（`gtk 0.19.0` / `webkit2gtk 3.1.0` / `glib 0.22.9`）专项升级彻底移除 `glib 0.18.5`（0 残留），并连带消除 `chrono 0.4.45` 与 `proc-macro-error 1.0.4` 两条 unmaintained 警告（`cargo audit` 警告 5 → 2）；风险记录已关闭并保留追溯，见 [decisions/glib-0.18-soundness-risk.md](decisions/glib-0.18-soundness-risk.md)。
- [ ] 待 `tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` `2.0.0` 正式版发布后，将 `src-tauri/Cargo.toml` 中可选测试依赖由 `2.0.0-next.1` 切回稳定版，并评估同步升级 JS 侧 `@wdio/tauri-plugin` / `@wdio/tauri-service`；下一次 Windows 原生集中验证窗口补跑 Tauri 2.13.1 GUI 交互与 E2E 回归。
- [ ] 持续跟随 WebdriverIO/@wdio 及浏览器工具升级，处理剩余 13 项 E2E 传递依赖 high 告警；当前由 `scripts/verify.py --profile audit` 透明登记 `GHSA-jmr9-qjv8-65gv`，`@puppeteer/browsers`/`extract-zip` 暂不覆盖，等待完整 provider 回归和工具链升级窗口；
- [x] 对 `serde_yaml`（上游 deprecated）迁移做独立 Spike：结论为**暂不迁移、保持观察**（无漏洞告警、使用面仅 2 处；若迁移首选 API 兼容的 `serde-yaml-ng` 并跑全量 round-trip 对照），记录见 [decisions/serde-yaml-migration.md](decisions/serde-yaml-migration.md)；
- [x] 重新生成并审阅 `docs/licenses.md`（2026-09-01：生成脚本改为读取 `frontend/package-lock.json` 的完整 `packages` 条目；Rust 431 条、npm 294 条、许可证字段缺失 0 条；重复生成结果稳定）。

## P1：引擎正确性

- [x] 建立真实语料 corpus（`src-tauri/tests/fixtures/real-world-corpus.yaml`，覆盖技术文档、产品文案、Markdown README、HTML/LaTeX 科研文本、单位/化学式/emoji、未闭合结构和 CRLF，8 条样本）；每条样本记录结构保护要求与当前预期输出。
- [x] 增加属性测试（`src-tauri/tests/properties.rs`，确定性伪随机语料：幂等性、任意规则选择不 panic、emoji grapheme 不拆分、CRLF/CR 换行还原、fenced code/行内代码/URL/邮箱/LaTeX/化学式保护、legacy key 归一化幂等，5 项测试）；
- [x] 增加注册表与 README 规则表一致性自动检查（`src-tauri/tests/readme_registry.rs`：表格行数、分类、展示名、「，默认关闭」后缀、stable key 与 `enabled_defaults` 一致性，2 项测试）；
- [x] 按真实技术语料扩展有限单位词典：补充二进制容量 `KiB/MiB/GiB/TiB` 和比特速率 `bps/kbps/Mbps/Gbps/Tbps`，并增加 `bit/bytes` 普通单词反例。
- [x] 完成 Placeholder 重构设计 Spike：比较受控 placeholder、全程 span/TextEdit、分段 rope 三方案，并用现有 fixture、真实语料和 1 MB `profile-stages` 基线做兼容性/性能归因；结论为暂不大规模重构，保持当前混合管线，记录见 [decisions/placeholder-migration.md](decisions/placeholder-migration.md)。

## P0：文本清洗工作流基线

- [x] 完成参考 `paper-assistant` 的功能对照和产品边界决策：CopyPolish 扩展为“文本清洗与规范排版”工具，但不解析 PDF/DOCX 文件本体、不加入翻译/AI/Grammarly；记录见 [decisions/text-cleaning-workflow.md](decisions/text-cleaning-workflow.md)。
- [x] 扩展规则元数据以区分清洗、字符转换、规范排版及风险等级，并保持 README、GUI、TUI 和 CLI 的稳定 key 兼容；`RuleMeta` 的说明、类型和风险字段已接入 Rust、GUI、TUI、README 一致性测试，stable key 和设置兼容性保持不变；
- [x] 设计并实现清洗/转换/排版的统一请求模型：`FormatRequest` 扩展 `replacements` 与 `conversion` 字段；预设只展开为统一请求模型，不复制规则实现；自定义替换在 span 保护前执行，简繁转换互斥并由请求模型保证；核心 phase/依赖顺序不变，用户不能拖拽覆盖；决策记录见 [decisions/unified-request-model.md](decisions/unified-request-model.md)。

## P1：来源文本清洗

- [x] 增加方括号、中文方括号引用角标清理：默认关闭，不能误删 Markdown 链接、代码、公式或 URL；
- [x] 增加连续空行和普通文本重复空格清理：保护代码、公式、表格和硬换行；当前已拆为 `cleanup.limit-blank-lines` 与 `cleanup.collapse-horizontal-spaces` 两个稳定 key；
- [x] 增加数值标点异常空格修复：显式覆盖小数点、时间/比例、数字分组场景，保留版本号/IP 连续点号数字链，并补充误改反例；规则默认关闭；
- [x] 增加康熙部首修复：采用 Unicode 17.0.0 `UnicodeData.txt` 的 214 项兼容分解映射，默认关闭并记录数据来源；
- 注：PDF 段内软换行修复与 `cleanup.cjk-internal-space` 正式验收已于 2026-12-19 迁入「Deferred：PDF / 学术来源文本清洗」。

## P1：CLI 非交互模式补齐（v0.7.0 优先）

- [x] 增加非交互 CLI 的 `--preset <copywriting|pdf-cleaning|technical-docs>` 参数：复用内置预设展开为统一 `FormatRequest`，与 `--rules`/`--enable`/`--disable` 组合时，预设作为基础、显式规则参数在其上微调；自定义字面量替换与简繁转换参数当前不实现，因此 `--preset` 仅展开规则选择，不含替换与转换。

## P1：来源文本清洗语料框架与评测基线

- [x] 建立本地语料收集规范（`docs/source-corpus-spec.md`）和评测脚本（`scripts/evaluate_corpus.py`），支持 TP/FP/FN 统计与误改率计算。
- 注：真实语料收集、`cleanup.cjk-internal-space` 正式验收与段内软换行 Go/No-Go 已于 2026-12-19 迁入「Deferred：PDF / 学术来源文本清洗」。

## P1：字符转换与用户工作流

- [x] 完成全角 ASCII 转半角 Spike/实现：不使用全文 NFKC；新增默认关闭的 `text.halfwidth-ascii`，仅转换全角 ASCII 字母/标点，全角数字继续由 `text.halfwidth-digits` 负责，并通过现有结构保护跳过链接、代码、公式和化学式；
- [x] 完成简繁转换 Spike 并用 `opencc-fmmseg`（MIT、OpenCC 风格词典 + FMM 分词）接入：确认许可证/纯 Rust/性能/体积（1 MB `s2t` ≈130 MB/s、字节增量约 2.1 MB），结构感知只转可编辑区间；以 `simplified-trad-conversion` 可选 feature 落地（默认构建不启用，保持占位）。决策与语义边界见 `docs/decisions/simplified-trad-conversion-spike.md`；
- [x] 增加自定义字面量替换（有序、仅 active、span 保护前执行、首版不支持正则）：作为请求层阶段随统一请求模型落地；
- [x] 在桌面 GUI 中接入替换列表和简繁转换选择器，完成请求透传、实时重排与 `rules.yaml` 持久化；
- [x] 补齐 GUI 替换/转换交互回归：覆盖组件操作、设置恢复、旧字段默认值、持久化、实时请求以及快捷键立即排版设置透传；
- [x] 增加并验证 GUI E2E 的替换/转换保存与重启恢复 spec：Linux/WSL 环境 环境 embedded provider 的设置保存与替换输出 3/3、Windows 当前 binary 3/3、重启恢复 write/read 各 1/1 通过；
- [x] 增加并验证简繁转换 feature 专用 GUI E2E 构建与 spec：Linux/WSL 环境 环境 与 Windows 独立 feature binary 均双向真实转换 2/2 通过；标准 W3C provider 不运行该 feature spec；
- [x] 确认简繁转换构建能力与 GUI 语义决策：默认构建不静默承诺 t2s/s2t，feature 构建通过 capability 明确启用；实现与正式发布 feature 是否默认开启分别按后续验收推进，记录见 [decisions/simplified-trad-capability.md](decisions/simplified-trad-capability.md)；
- [x] 在 TUI 中接入替换列表和简繁转换控件：通过 `Ctrl+E` 请求设置面板复用 `FormatRequest` 与共享 `rules.yaml`，支持替换增删/编辑/启停、转换模式循环、默认构建 capability 归一化和 feature 构建真实转换；
- [x] 增加中文文案、PDF 清洗和技术文档预设：通过 `get_presets` 同时接入 GUI/TUI，预设只展开为统一请求模型，不复制规则实现；PDF 预设只处理复制出的文本，不解析文件本体；
- [x] 增加实时/手动输出模式、自动/左右/上下布局和输入输出统计：手动模式保留显式“立即排版”动作，统计按 Unicode code point 计算并随设置持久化；
- [x] 增加复制后的显式动作（保留/复制并清空），不使用窗口失焦自动复制或自动清空；复制失败时不清空内容；
- [x] 增加静态帮助和首次使用提示，明确高风险清洗规则、结构保护和浏览器演示模式边界；首次提示状态仅保存在前端 localStorage，不改变 Rust/TUI 设置。

## P1：GUI 中文布局与排版（v0.7.0 进行中）

- [x] 按中文阅读习惯重排主界面：保留“原始文本 → 排版结果”工作流，突出编辑区层级，统一标题/正文/辅助说明字号与行距；
- [x] 将设置长列表改为按任务分类（排版规则、替换与转换、编辑与输出、外观显示、快捷键、隐私与存储），规则批量操作放回规则分类；
- [x] 修正模式相关文案：主界面标题、说明与空状态跟随实时/手动输出模式，不再固定宣称实时生成；
- [x] 优化操作位置与反馈：输入区对应清空动作，结果区对应复制动作，主操作使用明确的复制成功状态；
- [ ] 覆盖默认窗口（920×720）与最小窗口（800×600）、窄屏堆叠、浅色/深色主题、80%–125% 界面缩放与中英文混排渲染检查（Linux 侧已通过 Vitest 回归，渲染验收待 Windows 原生执行）；
- [x] 补充组件回归测试并执行 `frontend` + `checks` 验证；Windows 原生（WebView2/DPI/窗口控制/剪贴板）进入集中验证队列 Q4。

## P1：设置存储策略决策

- [x] 确认存储策略 ADR（[decisions/settings-storage-policy.md](decisions/settings-storage-policy.md)）并按方案 B 落地：exe 目录优先，不可写时回退平台应用数据目录并提示 `UsingAppDataFallback`；TUI/GUI 共用；6 项决策单测覆盖（同目录优先/双位置并存/只读回退/均不可读/探针/legacy 固定）。

## P0：开放 PR 评估与处置（2026-10-12 评估轮）

本节记录仓库**当前全部开放 PR**（14 项，全部来自 Dependabot）的评估结论与处置意见。评估基线：`dev` = `eff7f68`、`master` = `0d89eba`（v0.6.2 发布基线）；核对项包括 PR 基础分支、CI 状态、锁文件实际解析版本、advisory 影响范围、Actions tag SHA 与验证 profile 覆盖范围。

### 处置意见（按 PR）

| PR | 变更 | 基础分支 | CI | 处置意见 |
| --- | --- | --- | --- | --- |
| #102 | `actions/setup-node` 7.0.0 → 7.1.0 | `dev` | 全绿 | 可合并；SHA `949feb2` 与上游 tag `v7.1.0` 一致，`ci.yml` 由普通 CI 覆盖 |
| #99 | `actions/upload-artifact` 7.0.1 → 7.0.2 | `dev` | 全绿 | 可合并；SHA `cf430e0` 与 tag `v7.0.2` 一致，仅 `release.yml` 受影响，纳入发布演练复验 |
| #100 | `actions/download-artifact` 8.0.1 → 8.0.2 | `dev` | 全绿 | 可合并；SHA `9000827` 与 tag `v8.0.2` 一致，同上 |
| #97 | `vite` 8.3.0 → 8.3.1 | `dev` | 全绿 | 可合并（patch；需 `frontend` + `checks` + 许可证清单同步） |
| #96 | `vitest` 5.0.1 → 5.0.3 | `dev` | 全绿 | 可合并（patch；同上） |
| #94 | `@types/node` 26.6.2 → 26.6.3 | `dev` | 全绿 | 可合并（仅类型定义；同上） |
| #92 | `lucide-react` 1.48.0 → 1.49.0 | `dev` | 全绿 | 可合并（minor；同上） |
| #95 | `@tauri-apps/api` 2.11.1 → 2.12.1 | `dev` | 全绿 | 与 #93 合并为同一次 Tauri 2.12.x 升级；生产运行时依赖，需桌面 smoke |
| #93 | `tauri` 2.11.6 → 2.12.1（连带 wry 0.39、tao、brotli 9、html5ever 0.39 等） | `dev` | 全绿 | 与 #95 及 `@tauri-apps/cli` 2.12.x 同批；`rust` + `feature` + 许可证 + 审计门禁；Windows 原生验证（扩展 Q6） |
| #91 | `tauri-build` 2.6.3 → 2.7.1（连带 dom_query / html5ever 0.39 / selectors 等） | `dev` | 全绿 | 随 #93 同批；构建期依赖，仍建议 Windows 构建复验 |
| #101 | `tauri-plugin-wdio` 1.4.0 → 1.5.0 | `dev` | 全绿 | 暂缓：`e2e-wdio` feature 无任何 CI/profile 覆盖，且 JS 侧仍为 1.3.0（见跨 PR 发现 2、3） |
| #98 | `tauri-plugin-wdio-webdriver` 1.4.0 → 1.5.0（连带 Windows `webview2-com` / `windows` 0.62） | `dev` | 全绿 | 同 #101，另需 Windows provider 侧确认 |
| #89 | `frontend` `undici` 8.10.0 → 8.11.2（安全更新） | `master` | 全绿 | **关闭**：`dev` 已是 8.11.2，不直接改 `master`，随 dev → master 发布 PR 生效 |
| #90 | `e2e` `undici` 6.28.0 → 6.29.0、7.29.0 → 7.30.0（安全更新） | `master` | 全绿 | **关闭**：`dev` 的 overrides 已固定 6.28.1 / 7.29.1，即对应 advisory 的修复版本 |

说明：#89 / #90 是 Dependabot 安全更新，按 GitHub 行为定向默认分支 `master`；两项的修复在 `dev` 已存在（`dev` 前端锁文件 `undici` = 8.11.2，`e2e` overrides 解析为 6.28.1 / 7.29.1，均在 advisory 影响范围之外），直接合并会与 dev → master 流程在锁文件上产生分叉。

### 跨 PR 发现（当前无对应 PR）

1. **`--profile audit` 在 `dev` 当前不通过**（用 `scripts/verify.py` 自身的审计函数复现）：
   - 前端：`source-map-js` 1.2.1（`GHSA-68fv-2mgg-jv7q`，high，修复版 1.2.2，npm 报告 `fixAvailable=true`；`postcss`、`css-tree`、`@tailwindcss/node` 的 `^1.2.1` 约束允许 1.2.2，刷新锁文件即可）；
   - E2E：4 个未登记 advisory —— `GHSA-c475-qrg2-pj4r`（`basic-ftp` ≤ 6.2.0，已装 5.3.1，上游 latest 6.2.3，`get-uri` 仍约束 `^5.3.1`，属跨 major）、`GHSA-vfj7-8cjw-p6xm`（`braces` ≤ 3.0.3，上游 latest 即 3.0.3，暂无修复版）、`GHSA-gfhx-hw2g-v5hg`（`serialize-javascript` 7.1.1 → 7.1.2，已有同 major override 可直接抬高）、`GHSA-r4xh-jqrq-34v2`（`smol-toml` ≤ 1.8.0，上游 latest 1.9.1）；
   - 这些 advisory 的发布/修订时间在 2026-09-30 至 2026-10-05 之间，晚于本文件与 `CHANGELOG.md` 引用的 2026-09-30 审计结果，因此「审计通过」「前端 0 漏洞」的表述已过期，v0.7.0-pre1 发布前必须重跑；
   - `docs/decisions/e2e-audit-policy.json` 中 `extract-zip` 的 `review_after` 为 2026-10-06，已过期；`scripts/verify.py` 只读取 `accepted_advisories` 的 id，不检查 `review_after`，因此过期登记不会自动失败，需要人工复核或补一道显式检查。
2. **`e2e-wdio` feature 不在任何验证覆盖范围**：`--profile rust` 覆盖 default 与 `tui`，`--profile feature` 覆盖 `simplified-trad-conversion`，GitHub CI 也不构建 `e2e-wdio`（`tauri-plugin-wdio`、`tauri-plugin-wdio-webdriver` 均为该 feature 的可选依赖）。因此 #98 / #101 的「CI 全绿」不构成可编译证据；最低要求是合并前执行 `cargo check --manifest-path src-tauri/Cargo.toml --features e2e-wdio`，并考虑补入 profile。
3. **Rust 插件与 JS 侧版本脱节**：上游以同一版本号同步发布 Rust `tauri-plugin-wdio` 与 npm `@wdio/tauri-service` / `@wdio/tauri-plugin`（当前均为 1.5.0），而 `e2e` 仍固定 `@wdio/tauri-service` / `@wdio/tauri-plugin` 1.3.0（前端 devDependency 为 1.4.0）。单独抬高 Rust 插件到 1.5.0 会形成 1.5.0 ↔ 1.3.0 组合，需同批升级 JS 侧或暂缓。
4. **`.github/dependabot.yml` 未登记 `/e2e` npm ecosystem**，因此 `e2e` 依赖不会收到常规版本更新，只在安全更新时以默认分支（`master`）为目标的 PR 出现（#90 即属此类）。建议补充 `/e2e` 条目并沿用 `target-branch: dev`，同时确认每个 ecosystem 的 `open-pull-requests-limit`。
5. **Tauri 2.12.x 升级集不完整**：本轮只有 `@tauri-apps/api` 2.12.1（#95）与 Rust `tauri` 2.12.1（#93），`@tauri-apps/cli` 仍为 2.11.5（上游 latest 2.12.2）。`docs/upgrade-runbook.md` §5 要求先升级 `@tauri-apps/api` 与 `@tauri-apps/cli`，再评估 Rust `tauri` / `tauri-build`，因此三项应作为一次逻辑升级处理。
6. **`master` 定向安全更新缺少成文流程**：本轮出现两个以 `master` 为基线的安全更新 PR，而 `CONTRIBUTING.md` §2 规定变更经 dev → master 发布 PR 进入 `master`。建议在 `docs/upgrade-runbook.md`（或 `CONTRIBUTING.md` §10）明确安全修复到达 `master` 的路径，避免逐个直接合并造成锁文件分叉。

### 统一门禁提醒

- GitHub CI 只运行 `rust` / `frontend` / `checks` 三个 job，不运行 `--profile audit`、`--profile feature`、`--profile release` 与 E2E，因此 CI 全绿不等于 `CONTRIBUTING.md` §9 的 Definition of Done；
- 任何改动 `frontend/package-lock.json` 或 `src-tauri/Cargo.lock` 的 PR 都必须重新生成 `docs/licenses.md`（该清单记录精确版本，许可证门禁 `generate_licenses.py --check` 位于 `--profile audit` 内），否则合并后审计失败；
- 依赖升级的提交拆分与验证范围按 `docs/upgrade-runbook.md` §6、§8 执行，并在 `CHANGELOG.md` 的 `Unreleased` 记录。

### 建议处置顺序

1. 先恢复依赖门禁（见跨 PR 发现 1）：前端锁文件刷新到 `source-map-js` 1.2.2；E2E 抬高 `serialize-javascript` 与 `smol-toml` override；对 `basic-ftp`、`braces` 决定「修复」还是「限期风险接受」，并续期 `extract-zip` 登记；
2. 合并 Actions 三项（#102、#99、#100），在 `CHANGELOG.md` 记录，并把发布工作流的 artifact 上传/下载路径纳入下一次发布演练（Q7 / Q8）；
3. 合并前端 patch/minor 四项（#97、#96、#94、#92），逐项独立提交，重新生成 `docs/licenses.md`，执行 `frontend` + `checks` + `audit`；
4. 将 Tauri 2.12.x 作为一次逻辑升级处理（#95 + #93 + #91 + `@tauri-apps/cli` 2.12.x），执行 `rust` + `feature` + `audit` + 许可证清单与桌面 smoke，并把 Windows 原生验证并入 Q6 / Q8；
5. 暂缓 #98、#101，待 JS 侧版本协同与 `e2e-wdio` 编译检查（含 Windows provider 侧）完成后处理；
6. 关闭 #89、#90 并注明原因与跟踪位置（dev → master 发布 PR），在 master 同步后复核告警是否消除。

### 执行结果（2026-10-12）

- **已合并到 `dev`**：#102（`a1bd56e`）、#97（`f33a576`）、#94（`50f56b7`）、#92（`8f0a552`）、#95（`ace2a57`）、#91（`cae49e3`）、#96（`88d9d93`，Dependabot 自动 rebase 后合并）、#93（`ab568ea`，目标版本随上游更新为 `tauri` 2.12.2 后合并）；
- **依赖门禁已恢复**：前端 `source-map-js` 1.2.2、`smol-toml` 1.9.1；E2E `serialize-javascript` 7.1.2、新增 `smol-toml` override 1.9.1；`basic-ftp`（GHSA-c475-qrg2-pj4r）与 `braces`（GHSA-vfj7-8cjw-p6xm）登记为限期风险接受（复核期限 2026-11-30），`extract-zip` 两项接受续期至 2026-11-30；`python3 scripts/verify.py --profile audit` 通过（RustSec 0 漏洞、前端与 E2E npm 审计通过、SBOM 704 组件、许可证清单一致）；
- **Tauri 2.12.x 升级集已齐**：`@tauri-apps/api` 2.12.1（#95）、`tauri` 2.12.2（#93）、`tauri-build` 2.7.1（#91）与 `@tauri-apps/cli` 2.11.5 → 2.12.2（本分支提交）；
- **受阻**：#99、#100 修改 `.github/workflows/release.yml`，当前自动化身份缺少 `workflows` 权限（`refusing to allow a GitHub App to create or update workflow`），无法合并；需具备该权限的维护者合并，或改用带 `workflows` 范围的凭据；
- **暂缓**：#98、#101（`e2e-wdio` feature 无验证覆盖，且 JS 侧 `@wdio/tauri-service` / `@wdio/tauri-plugin` 仍为 1.3.0）；
- **已关闭**：#89、#90（安全修复已在 `dev`，随 dev → master 发布 PR 生效）；
- **未执行 / 待补**：`--profile feature`（当前 Linux 工作环境缺少 GTK / WebKitGTK 系统依赖，无法构建 Tauri crate）、E2E embedded/W3C provider 回归（同上）、Windows 原生 Tauri 2.12.x 构建与运行验证（见 [validation/windows.md](validation/windows.md) Q6）。

### 执行结果补充（2026-10-12 第二轮：E2E 工具链协同）

- **#103 落地**（`551c828`）：依赖门禁恢复、`@tauri-apps/cli` 2.11.5 → 2.12.2 与相关文档；
- **E2E wdio 工具链协同升级**：`@wdio/tauri-service` / `@wdio/tauri-plugin` 1.3.0 → 1.5.0（`e2e`）与前端 devDependency `@wdio/tauri-plugin` 1.4.0 → 1.5.0，随后合并 #98 / #101（Rust `tauri-plugin-wdio` / `tauri-plugin-wdio-webdriver` 1.4.0 → 1.5.0），消除 Rust 1.5.0 ↔ JS 1.3.0 的版本脱节；
- **`.github/dependabot.yml` 新增 `/e2e` npm ecosystem**（`target-branch: dev`）：e2e 依赖进入常规更新轨道，不再只在安全更新时以 `master` 为目标出现；
- **`docs/upgrade-runbook.md` 新增 §8.2**：成文安全修复到达 `master` 的路径，以及改动 `.github/workflows/**` 的 PR 需要 `workflows` 权限的合并限制；
- **本轮未执行（已入队列）**：`cargo check --features e2e-wdio` 与 E2E embedded / W3C provider 回归（当前 Linux 工作环境缺少 GTK / WebKitGTK 系统依赖，无法构建 Tauri crate）→ [validation/windows.md](validation/windows.md) Q9；
- **仍受阻**：#99、#100 以及 dev → master 推广 PR（含 `.github/workflows/**` 差异）需要具备 `workflows` 权限的维护者合并。

### 执行结果补充（2026-10-26 第三轮：安全门禁恢复与 PR 清理）

- **门禁再次变红并已恢复**（本 PR）：前端 `undici` 8.11.2 → 8.12.3、`vite` 8.3.1 → 8.3.5；E2E overrides `undici` 6.29.1 / 7.30.1、`serialize-javascript` 7.1.4、`ip-address` 10.7.5；`braces` 的 `GHSA-vfj7-8cjw-p6xm` 已被上游撤回，登记从 `e2e-audit-policy.json` 移除；`--profile audit` 重新通过（详见 [decisions/wdio-transitive-dependencies.md](decisions/wdio-transitive-dependencies.md) §9）；
- **已合并到 `dev`**：#118（`b08c983`，`actions/setup-python` 7.1.0，SHA 与上游 tag 一致）、#111（`3b80761`）、#105（`7570f2c`）、#107（`3e4aed8`）、#106（`c30ff6a`）、#109（`d493c75`）、#108（`ec5277e`）；
- **待处理**：#117（`tauri` 2.12.5）在 #107 落地后与 `Cargo.lock` 冲突，等待 Dependabot 自动 rebase 后合并；#113（`react` 19.3.1）Frontend 测试失败，不合并，改为协同升级 `react` + `react-dom`；#110（`opencc-fmmseg` 0.13.0）属 feature 依赖，需先执行 `--profile feature`；
- **已关闭**：#115、#114、#119（`dev` 已修复或不受影响）、#116（`dev` 已升到 vite 8.3.5）；
- **仍受阻**：#99、#100（`release.yml` 差异需要 `workflows` 权限）。#118 证明 `ci.yml` 的 Actions 升级可正常合并，限制实际集中在 `release.yml`，因此 dev → master 推广仍需维护者处理。

### 执行结果补充（2026-12-18 第四轮：Open Issues / PRs / Security 集中治理）

- **Issue #78 与 Actions 升级**：`ci.yml`（1 处）与 `release.yml`（3 处）补齐 `cache-workspaces: src-tauri`，并同步整合 #133（`setup-rust-toolchain` 2.0.1）与 #138（`setup-node` 7.2.0）；
- **安全回迁与常规依赖整合**：向 `dev` 集成分支回迁 #139（`e2e/cross-spawn` 7.1.2）、#137（`src-tauri/cookie` 0.18.4）、#140（`frontend/vite` 8.4.4），并整合 #125–#132、#136 与 #135（`opencc-fmmseg` 0.13.1，取代 #122 并移除 `zstd*`/`jobserver`），同步刷新 `docs/licenses.md`；
- **风险登记复核**：`e2e-audit-policy.json` 中 `extract-zip` 与 `basic-ftp` 续期至 `2027-03-31`（同步记录 `css-what` / `glob` / `minimatch` 跨 major 情况于 [decisions/wdio-transitive-dependencies.md](decisions/wdio-transitive-dependencies.md) §10）；[decisions/glib-0.18-soundness-risk.md](decisions/glib-0.18-soundness-risk.md) 记录上游 `tauri 2.13.1` 已脱离 `glib 0.18.5`，续期至 `2027-02-28` 待专项升级；
- **后续事项**：汇总 PR 合入 `dev` 后统一关闭已被整合/覆盖的旧 PR（#122–#140）；合并后按 [validation/windows.md](validation/windows.md) Q5 复核 `opencc-fmmseg 0.13.1` 的 Windows 双向简繁转换。

### 上一轮（2026-09-30）评估结论要点

- **#86（GUI 中文布局）存在两处必须修复的问题**：设置分类化后，现有 GUI E2E 未同步分类切换，导致 `selection-and-persistence`、`restart-settings`、`gui-visual-artifacts` 等 spec 访问未挂载控件；且设置底栏「恢复默认」在非规则分类仍调用规则恢复回调，语义误导。
- **#80（opencc-fmmseg 0.12.1）无版本不一致问题**：该 PR 分支的 `Cargo.toml` 已为 `0.12.0` 且与 `Cargo.lock` 一致，`dev` 已通过 #73 升级到 0.12.0。此前评估基于落后分支得出的「manifest/lock 不一致」结论不成立。
- **#80 的真实缺口是验证覆盖**：`scripts/verify.py` 的 Rust 步骤覆盖 default 与 `tui`，不覆盖 `simplified-trad-conversion`，因此 CI 绿灯不能证明简繁转换链路可用。
- **#69 / #67 / #65 / #64（Actions 跨主版本升级）CI 失败的直接原因是既有 `cli.rs` rustfmt 不合规**，而非 Actions 新版本本身；`dev` 已由 #77 修复该格式问题，这四个 PR 需更新基线后重新验证。

### 上一轮（2026-09-30）修复计划

- [x] #86：新增 E2E 设置分类切换辅助函数，更新所有跨分类访问的 spec（`selection-and-persistence`、`restart-settings`、`gui-visual-artifacts`、`simplified-trad-conversion`），并验证关闭重开设置时的分类状态行为；
- [x] #86：非规则分类移除底栏「恢复默认」，或在实现分类级恢复后使用明确命名的独立回调，禁止复用规则恢复回调（已改为「恢复默认规则」且仅在规则分类渲染）；
- [x] #80：为 `simplified-trad-conversion` feature 补充 Linux 可执行的构建/测试验证入口（新增 `--profile feature`），并登记 Windows 原生转换回归到集中验证队列（Q5）；
- [x] 复核低风险依赖 PR（#83、#81、#84、#82）并在合并后确认剩余 PR 状态：四项均已 squash 合并到 `dev`；
- [x] Tauri 相关 PR（#85、#79）汇总原生构建、打包与运行验证项：两项均已 rebase 到最新 `dev`、CI 通过并合并；原生构建与打包验证仍归入 [validation/windows.md](validation/windows.md) Q6；
- [x] #80（opencc-fmmseg 0.12.1）：确认 manifest `0.12.0` 约束与 lockfile `0.12.1` 一致（此前「版本不一致」结论不成立），以 `--features simplified-trad-conversion` 执行 clippy 与测试通过后合并；
- [x] #65、#64 更新基线后重跑 CI：两项已 rebase 到最新 `dev` 且 CI 全部通过；
- [x] #69、#67 联合验证发布链路上传/下载组合：见「P0：v0.7.0-pre1 发布准备」；
- [ ] 全部相关 GUI 与 Tauri 变更合并后，执行**一次集中 Windows 原生验证**，不按 PR 交替切换平台。

## P0：v0.7.0-pre1 发布准备（进行中）

本节记录 PR #86、#64、#65、#67、#69 的合并计划、必要安全审计与 `v0.7.0-pre1` 发布候选准备。**完成「准备」不等于授权发布**；实际 `publish=true` 与公开 Release 需在最终候选的构建与 Windows 验证通过后另行确认。

### 阶段一：安全审计

- [x] 在最终依赖基线上重新执行 `python3 scripts/verify.py --profile audit`，取新鲜结果，不沿用历史输出（`--profile audit` 通过：Rust 0 漏洞、前端 0 high/critical、E2E 残余 2 个已登记 advisory、SBOM 716 组件、许可证清单一致）
- [x] 核实前端 `undici` 等告警是否随依赖升级实际消除：确认 `npm audit --prefix frontend` 为 0 vulnerabilities，`undici@8.11.2` 实际消除，**不沿用此前「缓存旧结果」的未验证解释**
- [x] 分别核实 E2E `extract-zip` 的两个 advisory（GHSA-jmr9-qjv8-65gv、GHSA-7pqw-9j4j-h8q3）：影响范围、可用修复版本、依赖链与可利用条件：`extract-zip@2.0.1` 已是 npm latest，两个 advisory 均无 patched version
- [x] 复核 Rust `glib`（GHSA-wrw7-89jp-8q8g）与 [decisions/glib-0.18-soundness-risk.md](decisions/glib-0.18-soundness-risk.md) 的暴露范围（Linux 桌面构建路径，Windows/macOS 不涉及）：维持既有限期接受（复核期限 2026-12-31），确认仅影响 Linux GUI 资产
- [x] 无兼容修复时，在 [decisions/e2e-audit-policy.json](decisions/e2e-audit-policy.json) 与 [decisions/wdio-transitive-dependencies.md](decisions/wdio-transitive-dependencies.md) 登记**有期限、范围明确**的风险接受；不得为使审计变绿而扩大忽略范围或降级 WebdriverIO：另以同 major 版本区间 override 修复 `undici`/`brace-expansion`/`ip-address`（消除 14 个新 advisory）；`extract-zip` 的 GHSA-7pqw-9j4j-h8q3 新增限期登记，期限 2026-10-06
- [x] 审计结果区分：已修复 / 已接受的残余风险 / 仍阻塞发布的问题。

### 阶段二：合并 PR

- [x] **#86**：复核最终差异、检查状态与冲突后合并到 `dev`，不使用管理员绕过；Windows GUI 验证保持 `WINDOWS_VERIFICATION_PENDING`（已于 2026-09-30 squash 合并，三项 CI 检查 SUCCESS）；
- [x] **#65 → #64 → #69 → #67**：先在基于最新 `dev` 的临时集成分支上组合四项改动，核对官方升级说明、runner 要求、输入参数、artifact 名称/路径/权限与下载语义。

  组合分支 `integrate/actions-bumps` 合并四项时，`#65` 与 `#64` 在 `ci.yml` 的 Frontend job 产生冲突（修改同一 `checkout` 行），已按「新版本优先」取 `checkout` v7.0.1 + `setup-node` v7.0.0 解决，无冲突残留。

  逐版本核对官方 release notes 的结论：

  | Action | 升级 | 关键变更 | 对本仓库的影响 |
  | --- | --- | --- | --- |
  | `actions/checkout` | v4.4.0 → v7.0.1 | v5 持久化凭据改为独立文件；v6 要求 Node 24；v7 阻断 `pull_request_target` / `workflow_run` 的 fork checkout 并迁移 ESM | 全部使用 GitHub 托管 runner（`ubuntu-latest` / `windows-latest`），仓库无 `pull_request_target` / `workflow_run` 触发，**不受影响** |
  | `actions/setup-node` | v4.4.0 → v7.0.0 | v5–v6 转向 Node 24；v7 迁移 ESM、升级 `@actions/cache` 到 5.1.0，并**移除 dummy `NODE_AUTH_TOKEN` 导出** | 三个 job 仅用 `node-version-file` + `cache: npm`，仓库未使用 `NODE_AUTH_TOKEN` / `registry-url` / `always-auth`，**不受影响** |
  | `actions/upload-artifact` | v4.6.2 → v7.0.1 | v5–v6 转向 Node 24；v7 新增 `archive: false` 直传并迁移 ESM | 三处调用仍用 `name` + `path` + `retention-days: 7`，未使用新增的 `archive` 参数，输入语义未变 |
  | `actions/download-artifact` | v4.3.0 → v8.0.1 | v5 修正按 ID 单artifact下载的路径不一致；v6–v7 转向 Node 24；v8 默认在哈希不匹配时报错，并新增 `skip-decompress` | 四处调用**全部按 `name` 下载**（非 `artifact-ids`），v5 的路径变更不适用；下载物均为 zip 资产，v8 的跳过解压逻辑不影响；v8 的哈希失败即报错属于**更严格**的安全默认值，符合发布门禁需求 |

  YAML 解析校验通过（`ci.yml` 3 个 job、`release.yml` 6 个 job 结构完整）。

- [x] 在集成分支执行 `publish=false` 发布演练，验证 checkout、Node 初始化、Linux/Windows 构建、Windows 自动 smoke、artifact 上传/下载/汇总与哈希校验；
- [x] 组合演练成功后按序合并，每步确认基线与必需检查；合并后对最终基线**再次演练**，确保验证基线与交付基线一致。

  **合并结果**（均 squash 合入 `dev`，每步 CI 三项 SUCCESS）：

  | PR | 内容 | 合并 commit |
  | --- | --- | --- |
  | #86 | GUI 中文布局与排版 | `217779c` |
  | #65 | `actions/checkout` 4.4.0 → 7.0.1 | `b95e93b` |
  | #69 | `actions/upload-artifact` 4.6.2 → 7.0.1 | `ae14a72` |
  | #67 | `actions/download-artifact` 4.3.0 → 8.0.1 | `ba1f7e0` |
  | #64 | `actions/setup-node` 4.4.0 → 7.0.0 | `c8d5709` |
  | #87 | 预发布支持（见阶段三） | `dcab73c` |

  #64 与 #65 在 `ci.yml` Frontend job 修改同一 `checkout` 行而冲突，按「新版本优先」解决为 `checkout` v7.0.1 + `setup-node` v7.0.0。

  **组合演练**：`integrate/actions-bumps` 分支 run **36689011567**（tag `v0.7.0-pre1`，`publish=false`）——validate / build-linux / build-windows / windows-smoke / assemble 全部 `success`，publish `skipped`；产出 `CopyPolish-v0.7.0-pre1-release`、`release-linux-v0.7.0-pre1`、`release-windows-v0.7.0-pre1` 三个 artifact。

  **最终基线复验**：全部合并后对 `dev` 的 `dcab73c` 再次执行同一演练，run **36693479446** 同样五阶段全部 `success`，产出完整资产。**验证基线与交付基线一致**。

### 阶段三：预发布支持

- [x] `release.yml` 支持预发布：严格区分 `vX.Y.Z`（`--latest`）与 `vX.Y.Z-preN`（`--prerelease` 且不占用 latest），替换宽松 shell 通配符版本判断（PR #87，commit `dcab73c`）；
- [x] 保留 `publish=false` 演练模式、分支限制与最小权限；发布时要求非空 `expected_sha` 并严格核对 HEAD（同上，`expected_sha` 由可选改为必填）；
- [x] 补充版本/发布脚本测试，覆盖 `0.7.0-pre1` 在 `frontend/package.json`、`package-lock.json`、`src-tauri/tauri.conf.json`、`Cargo.toml`、`Cargo.lock` 与资产元数据中的一致性：新增 `tests/test_release_prerelease.py`（8 项），全量 `python3 -m unittest discover -s tests` 共 32 项通过；实际演练中 `prepare_release_version.py` + `check_version.py` 在 CI 内同步并校验 `0.7.0-pre1`；
- [x] 新增 `docs/archive/releases/v0.7.0-pre1.md` 发布说明（新 GUI、依赖更新、测试范围、已知限制、残余安全风险、简繁转换构建能力），未擅自改变正式发布资产的 feature 配置。

### 阶段四：最终候选验证

- [x] 在独立发布工作区执行 `python3 scripts/verify.py --profile release --tag v0.7.0-pre1`、`--profile feature`、`--profile audit` 与 `npm run typecheck --prefix e2e`；其中 release / feature / audit 已在 release workflow 的 validate job 内对 `v0.7.0-pre1` 实际执行通过（run 36693479446），E2E typecheck 亦在同一 job 通过；本地另执行 `--profile audit`、`--profile checks` 与全量 unittest（32 项）通过；
- [ ] 按项目分支流程将候选整合至 `master`，对**最终候选 SHA**执行完整演练；**当前尚未执行**：候选仍在 `dev`（`dcab73c`），等待 Windows 验证结果后决定是否推进 `master`；
- [ ] 集中 Windows 验证：`P0` 原生构建、资产校验、候选 GUI/TUI 启动 smoke、发布上传/下载链路；`P1` 中文 GUI 分类与布局、真实剪贴板、DPI/缩放、窗口控制、设置持久化、转换能力与 TUI 交互回归；`P2` 主题、字体与长文本视觉复核；
- [ ] 汇总 `PASS / FAIL / BLOCKED / NOT RUN`，给出「可发布」或「仍被哪些门禁阻塞」的明确结论。

## P2：E2E 收敛

- [x] Embedded provider 保留完整回归；标准 W3C provider 缩减为兼容性 smoke（session、主窗口、一次真实格式化、一次设置保存、退出清理）；`specs/w3c/smoke.spec.ts` 已建立，`wdio.webdriver.conf.ts` 与 `run-webdriver-specs.ts` 已同步指向 `specs/w3c/`，`package.json` 中各 `:webdriver` 专项脚本已移除。
- [x] 处置 GUI DPI 自动矩阵脚本（`run-gui-dpi-pair.ts`、`validate-gui-dpi-matrix.ts` 已删除，`test:gui-dpi` 命令移除；`run-gui-visual-artifacts.ts` 保留并记录 DPI 环境元数据）：DPI 采用发布前人工检查。
- [x] 所有会创建临时设置目录的 runner 均使用统一 `try/finally` 清理路径，并将非零子进程状态写入 `process.exitCode` 后退出循环；测试结果只记录摘要，不提交 artifact。

## P2：TUI 产品定位

- [x] 在「实验性 / Beta / 正式支持」中明确定位：**Beta**（CLI 参数、规则选择与 `rules.yaml` 格式保持兼容；终端显示能力取决于终端支持，SSH 不在验证范围）。README 终端版章节、发布资产说明（TUI 独立资产沿用既有 7 资产发布）已同步。

## P2：前端编排收敛

- [x] 将 `App.tsx` 的业务 hook 编排与设置组装抽出到 `useAppController`，不引入全局状态库；`App.tsx` 仅负责页面渲染和组件组合。
- [x] 为 `useAppController` 增加独立编排契约测试（`frontend/src/hooks/useAppController.test.ts`）：覆盖设置恢复、清空后的空输入保存、输入格式化/保存调度连接和浏览器演示模式。
- [x] 为浏览器 fallback 增加醒目的「演示模式」标识（`data-testid="demo-mode-banner"`），明确浏览器预览不代表桌面版 Rust 引擎的完整行为。

## P2：发布持续维护

- [x] 将 Rust、frontend 和 E2E 依赖审计统一纳入 `scripts/verify.py --profile audit`；E2E 已接受风险必须登记在 [decisions/e2e-audit-policy.json](decisions/e2e-audit-policy.json)，未登记 high/critical 或审计网络/JSON 失败仍阻断。
- [x] 持续执行依赖审计、许可证清单更新和工具链升级 Runbook；v0.6.2 安全维护周期已结束，该维护项转为 v0.7.0 持续维护。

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

## 历史验证记录

2026-09 的 Windows 原生复验与收尾记录已迁入 [archive/validation/windows-2026-09.md](archive/validation/windows-2026-09.md)；当前 Windows 自动验证无待闭环失败，后续仅在相关代码、工具链或诊断范围变化时按 [windows-e2e-runbook.md](windows-e2e-runbook.md) 复跑。
