/**
 * App 组件交互测试（Vitest + Testing Library，jsdom）。
 * mock 掉 @/lib/tauri，专注 UI 行为：
 * 输入→实时排版、设置弹窗规则开关与持久化、清除输入、启动时恢复用户设置。
 */
import { act, render, screen, waitFor, fireEvent } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App, { APP_NAME } from "./App";

// jsdom 不实现 window.matchMedia，需 mock 以支持主题 effect。
beforeEach(() => {
  Object.defineProperty(window, "matchMedia", {
    writable: true,
    value: vi.fn().mockImplementation((query: string) => ({
      matches: false,
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  });
});

const mocks = vi.hoisted(() => {
  const rules = [
    { key: "rule-a", section: "空格", name: "中英文之间增加空格", description: "在中文与拉丁字母之间增加空格。", example: { before: "在LeanCloud上", after: "在 LeanCloud 上" }, kind: "typography", risk: "safe", disputed: false, default: true },
    { key: "rule-b", section: "空格", name: "中文与数字之间增加空格", description: "在中文与数字之间增加空格。", example: { before: "花了5000元", after: "花了 5000 元" }, kind: "typography", risk: "safe", disputed: false, default: true },
    { key: "rule-c", section: "争议", name: "争议规则", description: "这是一条需要复核的规则。", example: { before: "旧", after: "新" }, kind: "typography", risk: "contextual", disputed: true, default: false },
  ];
  return {
    rules,
    isTauri: vi.fn(() => false),
    formatText: vi.fn(),
    getRules: vi.fn(),
    getEnabledDefaults: vi.fn(),
    getPresets: vi.fn(),
    getUserSettings: vi.fn(),
    saveUserSettings: vi.fn(),
    getAppVersion: vi.fn(),
    getBuildCapabilities: vi.fn(),
    importTextFile: vi.fn(),
    exportTextFile: vi.fn(),
    onFileDragHover: vi.fn(
      async (_handler: (payload: import("@/lib/tauri").FileDragHoverPayload) => void) => () => {},
    ),
    onFileDropResult: vi.fn(
      async (_handler: (payload: import("@/lib/tauri").FileDropResultPayload) => void) => () => {},
    ),
    onSettingsSyncedFromTray: vi.fn(
      async (_handler: (snapshot: import("@/lib/tauri").TraySyncedSettings) => void) => () => {},
    ),
  };
});

const clipboardWriteText = vi.fn();

vi.mock("@/lib/tauri", () => ({
  isTauri: () => mocks.isTauri(),
  formatText: mocks.formatText,
  formatTextDetailed: async (req: unknown) => {
    const text = await mocks.formatText(req);
    return {
      text,
      ruleHits: [],
      requestHits: { replacements: 0, conversion: 0 },
      totalChanges: 0,
      diff: null,
      diffSkipped: "demo",
    };
  },
  getRules: mocks.getRules,
  getEnabledDefaults: mocks.getEnabledDefaults,
  getPresets: mocks.getPresets,
  getSettingsPath: () => "C:\\src\\CopyPolish\\rules.yaml",
  getUserSettings: mocks.getUserSettings,
  saveUserSettings: mocks.saveUserSettings,
  getAppVersion: mocks.getAppVersion,
  getBuildCapabilities: mocks.getBuildCapabilities,
  importTextFile: mocks.importTextFile,
  exportTextFile: mocks.exportTextFile,
  onFileDragHover: mocks.onFileDragHover,
  onFileDropResult: mocks.onFileDropResult,
  normalizeCommandError: (cause: unknown) => ({
    code: "internal",
    message: cause instanceof Error ? cause.message : "操作失败，请检查输入后重试。",
  }),
  DEFAULT_SHORTCUT_SETTINGS: {
    enabled: true,
    bindings: {
      format_now: "CtrlOrCmd+Enter",
      copy_output: "CtrlOrCmd+Shift+KeyC",
      open_settings: "CtrlOrCmd+Comma",
    },
  },
  DEFAULT_GLOBAL_HOTKEY_SETTINGS: {
    enabled: false,
    binding: "CtrlOrCmd+Alt+Shift+KeyF",
    target: "current",
  },
  DEFAULT_TRAY_SETTINGS: {
    enabled: false,
    close_to_tray: false,
  },
  isDefaultGlobalHotkeySettings: (v: { enabled: boolean; binding: string; target: string } | undefined) =>
    !v || (!v.enabled && v.binding === "CtrlOrCmd+Alt+Shift+KeyF" && v.target === "current"),
  isDefaultTraySettings: (v: { enabled: boolean; close_to_tray: boolean } | undefined) =>
    !v || (!v.enabled && !v.close_to_tray),
  getDesktopRuntimeStatus: vi.fn(async () => ({
    trayActive: false,
    trayError: null,
    hotkeyStatus: "disabled",
    hotkeyBinding: null,
    hotkeyError: null,
  })),
  onClipboardFormatResult: vi.fn(async () => () => {}),
  onSettingsSyncedFromTray: mocks.onSettingsSyncedFromTray,
}));

// 默认排版实现：模拟引擎输出，便于断言防抖后的结果。
function mockFormat(transform: (text: string) => string) {
  mocks.formatText.mockImplementation((req: { text: string }) =>
    Promise.resolve(transform(req.text)),
  );
}

async function setup() {
  const user = userEvent.setup();
  render(<App />);
  // 等待初始化及设置恢复 effect 完成，避免异步状态更新落在未等待的 act scope 中。
  await waitFor(() => {
    expect(mocks.getRules).toHaveBeenCalled();
    expect(mocks.getEnabledDefaults).toHaveBeenCalled();
    expect(mocks.getUserSettings).toHaveBeenCalled();
    expect(mocks.getAppVersion).toHaveBeenCalled();
    expect(mocks.getBuildCapabilities).toHaveBeenCalled();
  });
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  return { user };
}

/** 打开设置弹窗并切换到指定分类（设置已按任务分类重构）。 */
async function openSettingsCategory(
  user: ReturnType<typeof userEvent.setup>,
  category: string,
) {
  await user.click(screen.getByTestId("open-settings"));
  await user.click(screen.getByTestId(`settings-category-${category}`));
}

beforeEach(() => {
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText: clipboardWriteText },
  });
  vi.clearAllMocks();
  mocks.isTauri.mockReturnValue(false);
  mocks.onSettingsSyncedFromTray.mockImplementation(async () => () => {});
  clipboardWriteText.mockResolvedValue(undefined);
  window.localStorage.clear();
  mocks.getRules.mockResolvedValue(mocks.rules);
  mocks.getEnabledDefaults.mockResolvedValue(["rule-a", "rule-b"]);
  mocks.getPresets.mockResolvedValue([]);
  mocks.getUserSettings.mockResolvedValue(null);
  mocks.saveUserSettings.mockResolvedValue(undefined);
  mocks.getAppVersion.mockResolvedValue("0.5.0-test");
  mocks.getBuildCapabilities.mockResolvedValue({ simplifiedTradConversion: true });
});

describe("App 主流程", () => {
  it("输入后经防抖调用排版并展示输出", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "hello");
    await waitFor(
      () => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(hello)"),
      { timeout: 2000 },
    );
    expect(mocks.formatText).toHaveBeenLastCalledWith({
      text: "hello",
      selection: { mode: "only", keys: ["rule-a", "rule-b"] },
      replacements: [],
      conversion: "none",
    });
  });

  it("清除输入会清空输入框与输出区", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "abc");
    await waitFor(
      () => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(abc)"),
      { timeout: 2000 },
    );
    await user.click(screen.getByTestId("clear-input"));
    expect(input).toHaveValue("");
    await waitFor(() => expect(screen.getByTestId("output-text")).toBeEmptyDOMElement());
    expect(screen.getByTestId("output-empty-state")).toBeInTheDocument();
  });

  it("复制结果保留内容，复制并清空在复制成功后清空输入和输出", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "待处理");
    await waitFor(() => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(待处理)"));

    await user.click(screen.getByTestId("copy-output"));
    expect(input).toHaveValue("待处理");
    expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(待处理)");

    await user.click(screen.getByTestId("copy-and-clear"));
    expect(writeText).toHaveBeenCalledWith("格式化(待处理)");
    expect(input).toHaveValue("");
    await waitFor(() => expect(screen.getByTestId("output-text")).toBeEmptyDOMElement());
  });

  it("复制并清空复制失败时保留输入和输出", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValueOnce(new Error("clipboard denied"));
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "复制失败");
    await waitFor(() => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(复制失败)"));

    await user.click(screen.getByTestId("copy-and-clear"));

    expect(input).toHaveValue("复制失败");
    expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(复制失败)");
    expect(screen.getByTestId("copy-and-clear")).toBeEnabled();
  });

  it("输入框显示示例型占位符，输出框空状态显示引导提示", async () => {
    await setup();
    expect(screen.getByTestId("demo-mode-banner")).toHaveTextContent(
      "演示模式：当前运行在浏览器预览中",
    );
    const input = screen.getByTestId("input-textarea");
    expect(input).toHaveAttribute(
      "placeholder",
      "请在这里粘贴或输入文字",
    );
    expect(input).toHaveClass("editor-text", "placeholder:text-muted-foreground/50");
    expect(screen.getByTestId("output-empty-state")).toHaveTextContent(
      "输入内容后，这里会自动显示排版结果",
    );
  });

  it("首次使用显示提示，查看说明后打开帮助并记住已查看状态", async () => {
    const { user } = await setup();

    expect(screen.getByTestId("first-run-notice")).toBeInTheDocument();
    await user.click(screen.getByTestId("first-run-help"));

    expect(screen.queryByTestId("first-run-notice")).not.toBeInTheDocument();
    expect(screen.getByTestId("help-dialog")).toBeInTheDocument();
    expect(window.localStorage.getItem("copypolish.first-run-notice-seen")).toBe("1");
  });

  it("帮助入口展示静态说明，首次提示可单独关闭", async () => {
    const { user } = await setup();

    await user.click(screen.getByTestId("first-run-dismiss"));
    expect(screen.queryByTestId("first-run-notice")).not.toBeInTheDocument();

    await user.click(screen.getByTestId("open-help"));
    expect(screen.getByTestId("help-dialog")).toHaveTextContent("高风险");
    expect(screen.getByTestId("help-dialog")).toHaveTextContent("浏览器演示模式");
  });

  it("输入内容后隐藏输出框空状态提示", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    await user.type(screen.getByTestId("input-textarea"), "hello");
    await waitFor(() =>
      expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(hello)"),
    );
    expect(screen.queryByTestId("output-empty-state")).not.toBeInTheDocument();
  });

  it("长文本显示处理提示并使用长文本排版流程", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    const longText = "中".repeat(50_000);
    await user.clear(screen.getByTestId("input-textarea"));
    await user.click(screen.getByTestId("input-textarea"));
    await user.paste(longText);

    expect(screen.getByTestId("long-text-status")).toHaveTextContent(
      "文本较长，处理可能需要更长时间",
    );
    await waitFor(
      () => expect(mocks.formatText).toHaveBeenCalledWith(expect.objectContaining({ text: longText })),
      { timeout: 2500 },
    );
  });

  it("键盘快捷键支持立即排版、复制和打开设置", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "hello");

    await act(async () => {
      fireEvent.keyDown(input, { code: "Enter", ctrlKey: true, key: "Enter" });
      await Promise.resolve();
    });
    await waitFor(() => expect(mocks.formatText).toHaveBeenCalledWith(expect.objectContaining({ text: "hello" })));

    await waitFor(() => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(hello)"));
    await act(async () => {
      fireEvent.keyDown(input, { code: "KeyC", ctrlKey: true, shiftKey: true, key: "C" });
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByTestId("copy-status")).toHaveTextContent("已复制"));

    document.body.focus();
    await act(async () => {
      fireEvent.keyDown(document.body, { code: "Comma", ctrlKey: true, key: "," });
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByTestId("settings-dialog")).toBeInTheDocument());
    await user.click(screen.getByTestId("settings-done"));
    await waitFor(() => expect(screen.getByTestId("open-settings")).toHaveFocus());
  });

  it("设置弹窗使用稳定滚动布局并完整显示主题、规则和底部操作", async () => {
    const { user } = await setup();
    await user.click(screen.getByTestId("open-settings"));
    const dialog = screen.getByTestId("settings-dialog");
    expect(dialog).toBeVisible();
    expect(dialog).toHaveClass(
      "h-[min(720px,calc(100vh-2rem))]",
      "w-[min(760px,calc(100vw-2rem))]",
      "max-h-[calc(100vh-2rem)]",
      "max-w-[calc(100vw-2rem)]",
      "sm:min-h-130",
      "sm:min-w-150",
    );
    // 标题栏标题与说明采用同一行基线对齐的长单行布局。
    expect(screen.getByText(APP_NAME).parentElement).toHaveClass("items-baseline");
    expect(screen.getByTestId("settings-dialog")).toContainElement(
      screen.getByRole("heading", { name: "设置" }),
    );
    // 默认展示“排版规则”分类，分类导航与滚动区同时存在。
    expect(screen.getByTestId("settings-category-nav")).toBeInTheDocument();
    expect(screen.getByTestId("settings-category-rules")).toHaveAttribute("aria-current", "true");
    expect(screen.getByText(/^排版规则：/)).toBeVisible();
    expect(screen.getByTestId("settings-scroll-area")).toBeInTheDocument();
    expect(screen.queryByTestId("settings-drag-region")).not.toBeInTheDocument();
    expect(screen.queryByTestId("settings-resize-handle")).not.toBeInTheDocument();
    expect(screen.getByTestId("settings-footer")).toBeInTheDocument();
    expect(screen.getByTestId("settings-file-info")).toHaveTextContent("设置文件：");
    const settingsPathEl = screen.getByTestId("settings-path");
    expect(settingsPathEl).toHaveAttribute(
      "title",
      "C:\\src\\CopyPolish\\rules.yaml",
    );
    expect(settingsPathEl).toHaveAttribute(
      "aria-label",
      "点击复制设置文件完整路径：C:\\src\\CopyPolish\\rules.yaml",
    );
    expect(settingsPathEl).toHaveAttribute("type", "button");
    expect(settingsPathEl).toHaveClass("underline", "decoration-dotted", "underline-offset-4");
    // 下划线只作用于路径本身，“设置文件：”标签不带下划线。
    expect(screen.getByTestId("settings-path-label")).not.toHaveClass("underline");
    expect(settingsPathEl).toHaveTextContent("rules.yaml");
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    expect(screen.getByTestId("settings-version")).toHaveTextContent("版本 0.5.0-test");
    expect(screen.getByTestId("settings-footer")).toHaveClass("px-4", "py-4", "sm:px-6");
    expect(screen.getByTestId("settings-actions")).toBeInTheDocument();
    // 规则分类：展示规则分组说明，风险标注与展示顺序保持不变。
    expect(screen.getByText("中英文之间增加空格")).toBeVisible();
    expect(screen.getByText("在中文与拉丁字母之间增加空格。")).toBeVisible();
    const safeRule = screen.getByTestId("rule-rule-a").parentElement;
    expect(safeRule).not.toBeNull();
    expect(safeRule).toHaveTextContent("[排版]");
    expect(safeRule).toHaveTextContent("· 低风险");
    expect(safeRule).toHaveTextContent("在中文与拉丁字母之间增加空格。");
    expect(screen.getByText("中文与数字之间增加空格")).toBeVisible();
    expect(screen.getByText("争议规则")).toBeVisible();
    // 默认开启的规则展示在默认关闭的规则之前（仅展示顺序，不影响执行顺序）。
    const defaultRule = screen.getByTestId("rule-rule-a");
    const disputedRule = screen.getByTestId("rule-rule-c");
    expect(defaultRule.compareDocumentPosition(disputedRule) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // 外观显示分类：主题为跟随系统勾选框，浅色/深色为单选项（默认勾选跟随时禁用）。
    await user.click(screen.getByTestId("settings-category-appearance"));
    expect(screen.getByText("主题")).toBeVisible();
    expect(screen.getByTestId("theme-options")).toBeInTheDocument();
    expect(screen.getByTestId("theme-options")).toHaveClass("grid-cols-3");
    expect(screen.getByTestId("theme-options").children).toHaveLength(3);
    expect(screen.getByTestId("theme-system")).toBeInTheDocument();
    expect(screen.getByTestId("theme-system")).toHaveAttribute("role", "checkbox");
    expect(screen.getByTestId("theme-system")).toBeChecked();
    expect(screen.getByTestId("theme-light")).toBeDisabled();
    expect(screen.getByTestId("theme-dark")).toBeDisabled();
    expect(screen.getByTestId("font-settings")).toBeInTheDocument();
    expect(screen.getByTestId("font-select")).toHaveValue("system");
    expect(screen.getByTestId("reset-font")).toBeInTheDocument();
    expect(screen.getByTestId("editor-font-size-select")).toHaveValue("normal");
    expect(screen.getByTestId("ui-scale-select")).toHaveValue("normal");
    // 规则批量操作只在“排版规则”分类出现，避免看起来作用于整个设置窗口。
    await user.click(screen.getByTestId("settings-category-rules"));
    // 辅助按钮与完成按钮均存在。
    expect(screen.getByTestId("select-all")).toBeInTheDocument();
    expect(screen.getByTestId("select-none")).toBeInTheDocument();
    expect(screen.getByTestId("reset-defaults")).toHaveTextContent("恢复默认规则");
    expect(screen.getByTestId("settings-done")).toBeInTheDocument();
    // 设置文件位于底部左侧区域，完成按钮仍位于右侧操作区内。
    const actionRow = screen.getByTestId("settings-actions").parentElement;
    expect(actionRow).not.toBeNull();
    expect(screen.getByTestId("settings-actions")).toContainElement(screen.getByTestId("settings-done"));
    expect(screen.getByTestId("settings-actions")).toHaveClass("flex-wrap", "items-center");
  });

  it("设置分类切换会卸载其他分类内容，且规则批量操作仅在规则分类可见", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    await openSettingsCategory(user, "rules");

    // 规则分类：规则复选框与批量操作都可见。
    expect(screen.getByTestId("rule-rule-a")).toBeInTheDocument();
    expect(screen.getByTestId("select-all")).toBeInTheDocument();
    expect(screen.getByTestId("reset-defaults")).toBeInTheDocument();
    // 转换控件属于“替换与转换”，此时不应挂载。
    expect(screen.queryByTestId("conversion-select")).not.toBeInTheDocument();
    expect(screen.queryByTestId("theme-system")).not.toBeInTheDocument();

    // 切换到替换与转换：规则复选框与规则批量操作卸载，转换控件挂载。
    await user.click(screen.getByTestId("settings-category-transform"));
    expect(screen.getByTestId("conversion-select")).toBeInTheDocument();
    expect(screen.queryByTestId("rule-rule-a")).not.toBeInTheDocument();
    // 非规则分类不提供规则批量操作，避免“恢复默认”误改规则。
    expect(screen.queryByTestId("select-all")).not.toBeInTheDocument();
    expect(screen.queryByTestId("select-none")).not.toBeInTheDocument();
    expect(screen.queryByTestId("reset-defaults")).not.toBeInTheDocument();

    // 切换到外观显示：主题控件挂载，仍无规则批量操作。
    await user.click(screen.getByTestId("settings-category-appearance"));
    expect(screen.getByTestId("theme-system")).toBeInTheDocument();
    expect(screen.queryByTestId("conversion-select")).not.toBeInTheDocument();
    expect(screen.queryByTestId("reset-defaults")).not.toBeInTheDocument();

    // 回到规则分类：批量操作恢复可用。
    await user.click(screen.getByTestId("settings-category-rules"));
    expect(screen.getByTestId("select-all")).toBeInTheDocument();
    expect(screen.getByTestId("rule-rule-a")).toBeInTheDocument();
  });

  it("非规则分类点击底栏不会触发规则恢复", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    await openSettingsCategory(user, "rules");
    await user.click(screen.getByTestId("select-none"));
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ enabled: [] }),
      ),
    );
    vi.mocked(mocks.saveUserSettings).mockClear();

    // 切到隐私分类：底栏只剩“完成”，不存在恢复默认入口。
    await user.click(screen.getByTestId("settings-category-privacy"));
    expect(screen.queryByTestId("reset-defaults")).not.toBeInTheDocument();
    expect(screen.getByTestId("restore-last-input")).toBeInTheDocument();

    await user.click(screen.getByTestId("settings-done"));
    // 未发生规则启用集变更。
    expect(mocks.saveUserSettings).not.toHaveBeenCalledWith(
      expect.objectContaining({ enabled: ["rule-a", "rule-b"] }),
    );
  });

  it("设置弹窗中开关规则会立即持久化用户设置", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    await user.click(screen.getByTestId("open-settings"));

    const checkboxC = screen.getByTestId("rule-rule-c");
    expect(checkboxC).not.toBeChecked();
    await user.click(checkboxC);
    expect(checkboxC).toBeChecked();

    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith({
        enabled: ["rule-a", "rule-b", "rule-c"],
        last_input: "",
        theme: "system",
        font: "system",
        editor_font_size: "normal",
        ui_scale: "normal",
        output_mode: "realtime",
        layout_mode: "auto",
        shortcuts: {
          enabled: true,
          bindings: {
            format_now: "CtrlOrCmd+Enter",
            copy_output: "CtrlOrCmd+Shift+KeyC",
            open_settings: "CtrlOrCmd+Comma",
          },
        },
        replacements: [],
        conversion: "none",
      }),
    );

    // 关闭再打开，状态保持。
    await user.click(screen.getByTestId("settings-done"));
    await user.click(screen.getByTestId("open-settings"));
    expect(screen.getByTestId("rule-rule-c")).toBeChecked();
  });

  it("全不选会把启用集清空并重排", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    await user.click(screen.getByTestId("open-settings"));
    await user.click(screen.getByTestId("select-none"));
    expect(screen.getByTestId("rule-rule-a")).not.toBeChecked();
    expect(screen.getByTestId("rule-rule-b")).not.toBeChecked();
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ enabled: [] }),
      ),
    );
    await waitFor(() =>
      expect(mocks.formatText).toHaveBeenCalledWith({
        text: "",
        selection: { mode: "none" },
        replacements: [],
        conversion: "none",
      }),
    );
  });

  it("启动时恢复上次保存的设置与输入内容", async () => {
    mocks.getUserSettings.mockResolvedValue({
      enabled: ["rule-c"],
      last_input: "上次输入",
      restore_last_input: true,
      theme: "dark",
      font: "pingfang",
      editor_font_size: "large",
      ui_scale: "small",
      replacements: [],
      conversion: "none",
      notices: [],
    });
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    expect(screen.getByTestId("input-textarea")).toHaveValue("上次输入");
    await waitFor(
      () => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(上次输入)"),
      { timeout: 2000 },
    );
    await user.click(screen.getByTestId("open-settings"));
    expect(screen.getByTestId("rule-rule-c")).toBeChecked();
    expect(screen.getByTestId("rule-rule-a")).not.toBeChecked();
    // 主题被正确恢复到深色。
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");
    // 外观显示分类恢复上次保存的字体、字号与界面缩放。
    await user.click(screen.getByTestId("settings-category-appearance"));
    expect(screen.getByTestId("font-select")).toHaveValue("pingfang");
    expect(screen.getByTestId("editor-font-size-select")).toHaveValue("large");
    expect(screen.getByTestId("ui-scale-select")).toHaveValue("small");
  });

  it("主题切换会立即应用并持久化", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    await openSettingsCategory(user, "appearance");

    // 默认勾选“跟随系统”，浅色/深色被禁用；先取消跟随时自动按系统偏好（mock 为浅色）切换。
    await user.click(screen.getByTestId("theme-system"));
    expect(screen.getByTestId("theme-system")).not.toBeChecked();
    expect(document.documentElement).toHaveAttribute("data-theme", "light");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ theme: "light" }),
      ),
    );

    // 取消跟随后可切换到 dark。
    await user.click(screen.getByTestId("theme-dark"));
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");

    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ theme: "dark" }),
      ),
    );

    // 切换到 light。
    await user.click(screen.getByTestId("theme-light"));
    expect(document.documentElement).toHaveAttribute("data-theme", "light");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ theme: "light" }),
      ),
    );
  });

  it("取消跟随系统时按系统深色偏好切换到深色，重新勾选恢复跟随", async () => {
    mockFormat((t) => t);
    // 系统偏好为深色。
    Object.defineProperty(window, "matchMedia", {
      writable: true,
      value: vi.fn().mockImplementation((query: string) => ({
        matches: query === "(prefers-color-scheme: dark)",
        media: query,
        onchange: null,
        addListener: vi.fn(),
        removeListener: vi.fn(),
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
        dispatchEvent: vi.fn(),
      })),
    });
    const { user } = await setup();
    await openSettingsCategory(user, "appearance");

    await user.click(screen.getByTestId("theme-system"));
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ theme: "dark" }),
      ),
    );

    // 重新勾选跟随系统。
    await user.click(screen.getByTestId("theme-system"));
    expect(screen.getByTestId("theme-system")).toBeChecked();
    expect(screen.getByTestId("theme-light")).toBeDisabled();
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ theme: "system" }),
      ),
    );
  });

  it("字体切换与恢复默认会立即应用并持久化", async () => {
    const { user } = await setup();
    await openSettingsCategory(user, "appearance");

    await user.selectOptions(screen.getByTestId("font-select"), "pingfang");
    expect(screen.getByTestId("font-select")).toHaveValue("pingfang");
    expect(document.documentElement.style.getPropertyValue("--app-font-family")).toContain("PingFang SC");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ font: "pingfang" }),
      ),
    );

    await user.click(screen.getByTestId("reset-font"));
    expect(screen.getByTestId("font-select")).toHaveValue("system");
    expect(document.documentElement.style.getPropertyValue("--app-font-family")).toContain("system-ui");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ font: "system" }),
      ),
    );
  });

  it("字号和缩放下拉框切换会立即应用并持久化", async () => {
    const { user } = await setup();
    await openSettingsCategory(user, "appearance");

    // 输入框与输出框共享同一字号入口。
    expect(screen.getByTestId("input-textarea")).toHaveClass("editor-text");
    expect(screen.getByTestId("output-text")).toHaveClass("editor-text");

    // 输入卡片与输出卡片使用一致的等高布局约束。
    const cards = screen.getByTestId("input-textarea").closest(".bg-card");
    const outputCard = screen.getByTestId("output-text").closest(".bg-card");
    expect(cards).not.toBeNull();
    expect(outputCard).not.toBeNull();
    for (const cls of ["h-full", "min-h-0", "min-w-0", "flex-col"]) {
      expect(cards).toHaveClass(cls);
      expect(outputCard).toHaveClass(cls);
    }

    // 输出滚动容器与输入 textarea 的内容内边距保持一致（px-3 py-2）。
    const outputScroller = screen.getByTestId("output-scroller");
    expect(outputScroller).toHaveClass("px-3", "py-2");
    expect(screen.getByTestId("scaled-app-content").firstElementChild).toHaveClass(
      "grid-rows-2",
      "lg:grid-cols-2",
      "lg:grid-rows-1",
    );

    await user.selectOptions(screen.getByTestId("editor-font-size-select"), "large");
    expect(document.documentElement.style.getPropertyValue("--editor-font-size")).toBe("16px");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ editor_font_size: "large" }),
      ),
    );

    await user.selectOptions(screen.getByTestId("ui-scale-select"), "small");
    expect(document.documentElement.style.getPropertyValue("--app-ui-scale")).toBe("0.9");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ ui_scale: "small" }),
      ),
    );
  });

  it("输出模式、布局和输入输出统计可用且手动模式不自动刷新", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    await openSettingsCategory(user, "output");
    await user.selectOptions(screen.getByTestId("output-mode-select"), "manual");
    await user.selectOptions(screen.getByTestId("layout-mode-select"), "vertical");
    await user.click(screen.getByTestId("settings-done"));

    const input = screen.getByTestId("input-textarea");
    await user.type(input, "中文👍");
    expect(screen.getByTestId("input-stats")).toHaveTextContent("输入：3 字符");
    expect(screen.getByTestId("output-text")).toHaveTextContent("");
    expect(screen.getByTestId("editor-layout")).toHaveClass("grid-rows-2");

    await user.keyboard("{Control>}{Enter}{/Control}");
    await waitFor(() => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(中文👍)"));
    expect(screen.getByTestId("output-stats")).toHaveTextContent("输出：8 字符");
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({ output_mode: "manual", layout_mode: "vertical" }),
      ),
    );
  });

  it("设置加载提醒会显示在主界面和设置窗口", async () => {
    mocks.getUserSettings.mockResolvedValue({
      enabled: ["rule-a", "rule-b"],
      last_input: "",
      theme: "system",
      font: "system",
      editor_font_size: "normal",
      ui_scale: "normal",
      notices: ["primary_settings_corrupt_recovered_from_backup"],
    });
    const { user } = await setup();
    expect(screen.getByTestId("settings-load-notices")).toHaveTextContent(
      "设置文件损坏，已从 rules.yaml.bak 恢复。",
    );
    await user.click(screen.getByTestId("open-settings"));
    expect(screen.getByTestId("settings-load-notice-primary_settings_corrupt_recovered_from_backup")).toBeInTheDocument();
  });

  it("替换列表和简繁转换会实时更新请求并持久化", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    await user.type(screen.getByTestId("input-textarea"), "TODO");
    await waitFor(() => expect(screen.getByTestId("output-text")).toHaveTextContent("格式化(TODO)"));

    await openSettingsCategory(user, "transform");
    await waitFor(() => expect(screen.getByText("当前构建已包含简繁转换能力。")).toBeInTheDocument());
    await waitFor(() => expect(screen.getByTestId("replacement-add")).toBeEnabled());
    await user.click(screen.getByTestId("replacement-add"));
    await waitFor(() => expect(screen.getByTestId("replacement-from-0")).toBeInTheDocument());
    await user.type(screen.getByTestId("replacement-from-0"), "TODO");
    await user.type(screen.getByTestId("replacement-to-0"), "待办");
    await user.selectOptions(screen.getByTestId("conversion-select"), "s2t");

    await waitFor(() =>
      expect(mocks.formatText).toHaveBeenLastCalledWith({
        text: "TODO",
        selection: { mode: "only", keys: ["rule-a", "rule-b"] },
        replacements: [{ from: "TODO", to: "待办", active: true }],
        conversion: "s2t",
      }),
    );
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          replacements: [{ from: "TODO", to: "待办", active: true }],
          conversion: "s2t",
        }),
      ),
    );

    await user.click(screen.getByTestId("replacement-remove-0"));
    await waitFor(() =>
      expect(mocks.formatText).toHaveBeenLastCalledWith({
        text: "TODO",
        selection: { mode: "only", keys: ["rule-a", "rule-b"] },
        replacements: [],
        conversion: "s2t",
      }),
    );
  });

  it("启动恢复替换项、转换模式和最近输入", async () => {
    mocks.getUserSettings.mockResolvedValue({
      enabled: ["rule-a", "rule-b"],
      last_input: "TODO",
      restore_last_input: true,
      theme: "system",
      font: "system",
      editor_font_size: "normal",
      ui_scale: "normal",
      shortcuts: {
        enabled: true,
        bindings: {
          format_now: "CtrlOrCmd+Enter",
          copy_output: "CtrlOrCmd+Shift+KeyC",
          open_settings: "CtrlOrCmd+Comma",
        },
      },
      replacements: [{ from: "TODO", to: "待办", active: false }],
      conversion: "t2s",
      notices: [],
    });
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();

    expect(screen.getByTestId("input-textarea")).toHaveValue("TODO");
    await waitFor(() =>
      expect(mocks.formatText).toHaveBeenCalledWith({
        text: "TODO",
        selection: { mode: "only", keys: ["rule-a", "rule-b"] },
        replacements: [{ from: "TODO", to: "待办", active: false }],
        conversion: "t2s",
      }),
    );

    await openSettingsCategory(user, "transform");
    expect(screen.getByTestId("replacement-from-0")).toHaveValue("TODO");
    expect(screen.getByTestId("replacement-to-0")).toHaveValue("待办");
    expect(screen.getByTestId("replacement-active-0")).not.toBeChecked();
    expect(screen.getByTestId("conversion-select")).toHaveValue("t2s");
  });
});

describe("快捷键配置", () => {
  it("默认启用时组合键生效，关闭总开关后全部失效并持久化", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "hello");

    // 默认启用：Ctrl+Enter 触发排版。
    await user.keyboard("{Control>}{Enter}{/Control}");
    await waitFor(() =>
      expect(mocks.formatText).toHaveBeenCalledWith(
        expect.objectContaining({ text: "hello" }),
      ),
    );

    // 打开设置并关闭总开关。
    await openSettingsCategory(user, "shortcuts");
    const toggle = screen.getByTestId("shortcuts-toggle");
    expect(toggle).toBeChecked();
    await user.click(toggle);
    expect(toggle).not.toBeChecked();
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          shortcuts: expect.objectContaining({ enabled: false }),
        }),
      ),
    );

    // 关闭后：先关掉设置弹窗，再验证组合键全部失效。
    await user.click(screen.getByTestId("settings-done"));
    await waitFor(() => expect(screen.getByTestId("open-settings")).toHaveFocus());
    mocks.formatText.mockClear();
    clipboardWriteText.mockClear();
    await user.keyboard("{Control>}{Enter}{/Control}");
    fireEvent.keyDown(input, { code: "KeyC", ctrlKey: true, shiftKey: true, key: "C" });
    fireEvent.keyDown(document.body, { code: "Comma", ctrlKey: true, key: "," });
    expect(mocks.formatText).not.toHaveBeenCalled();
    expect(clipboardWriteText).not.toHaveBeenCalled();
    expect(screen.queryByTestId("settings-dialog")).toBeNull();

    // 重新开启后恢复监听。
    await user.click(screen.getByTestId("open-settings"));
    await user.click(screen.getByTestId("shortcuts-toggle"));
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          shortcuts: expect.objectContaining({ enabled: true }),
        }),
      ),
    );
  });

  it("IME 组合态按键不触发快捷键", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "n");

    fireEvent.keyDown(input, {
      code: "Enter",
      ctrlKey: true,
      key: "Enter",
      isComposing: true,
      keyCode: 229,
    });
    expect(mocks.formatText).not.toHaveBeenCalled();
    expect(input).toHaveValue("n");
  });

  it("修改绑定后新组合键生效；重复绑定被拒绝", async () => {
    mockFormat((t) => `格式化(${t})`);
    const { user } = await setup();
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "abc");

    await openSettingsCategory(user, "shortcuts");
    const editButton = screen.getByTestId("shortcut-edit-format_now");
    expect(screen.getByTestId("shortcut-value-format_now")).toHaveTextContent("Ctrl/Cmd + Enter");
    await user.click(editButton);
    fireEvent.keyDown(editButton, { code: "KeyR", ctrlKey: true, key: "r" });
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          shortcuts: expect.objectContaining({
            bindings: expect.objectContaining({ format_now: "CtrlOrCmd+KeyR" }),
          }),
        }),
      ),
    );
    await user.click(screen.getByTestId("settings-done"));
    await waitFor(() => expect(screen.getByTestId("open-settings")).toHaveFocus());

    // 新绑定生效，旧绑定失效。
    // 清除输入阶段正常防抖排版产生的调用，只观察快捷键事件本身。
    mocks.formatText.mockClear();
    fireEvent.keyDown(input, { code: "Enter", ctrlKey: true, key: "Enter" });
    expect(mocks.formatText).not.toHaveBeenCalled();
    fireEvent.keyDown(input, { code: "KeyR", ctrlKey: true, key: "r" });
    await waitFor(() =>
      expect(mocks.formatText).toHaveBeenCalledWith(
        expect.objectContaining({ text: "abc" }),
      ),
    );

    // 重复绑定被拒绝：copy_output 尝试占用 Ctrl/Cmd+R。
    await user.click(screen.getByTestId("open-settings"));
    const copyEdit = screen.getByTestId("shortcut-edit-copy_output");
    await user.click(copyEdit);
    fireEvent.keyDown(copyEdit, { code: "KeyR", ctrlKey: true, key: "r" });
    expect(screen.getByTestId("shortcut-status")).toHaveTextContent("已被「立即排版」占用");
    expect(screen.getByTestId("shortcut-value-copy_output")).toHaveTextContent("Ctrl/Cmd + Shift + C");
  });

  it("恢复默认快捷键会持久化默认值并重启恢复关闭的总开关", async () => {
    mockFormat((t) => t);
    mocks.getUserSettings.mockResolvedValue({
      enabled: [],
      last_input: "",
      theme: "system",
      font: "system",
      editor_font_size: "normal",
      ui_scale: "normal",
      notices: [],
      shortcuts: {
        enabled: true,
        bindings: {
          format_now: "CtrlOrCmd+KeyR",
          copy_output: "CtrlOrCmd+Shift+KeyC",
          open_settings: "CtrlOrCmd+Comma",
        },
      },
    });
    const { user } = await setup();
    await openSettingsCategory(user, "shortcuts");
    await user.click(screen.getByTestId("reset-shortcuts"));
    await waitFor(() =>
      expect(mocks.saveUserSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          shortcuts: expect.objectContaining({
            enabled: true,
            bindings: expect.objectContaining({ format_now: "CtrlOrCmd+Enter" }),
          }),
        }),
      ),
    );
    expect(screen.getByTestId("shortcut-value-format_now")).toHaveTextContent("Ctrl/Cmd + Enter");
  });

  it("默认不持久化用户正文（隐私默认关闭 restore_last_input）", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    const input = screen.getByTestId("input-textarea");
    await user.type(input, "敏感正文内容");
    // 等待防抖持久化
    await waitFor(() => expect(mocks.saveUserSettings).toHaveBeenCalled());
    // 最后一次持久化调用中不应包含 last_input
    const lastCall = mocks.saveUserSettings.mock.calls.at(-1)?.[0] as
      | { last_input?: string }
      | undefined;
    expect(lastCall?.last_input).toBe("");
  });

  it("开启 restore_last_input 后持久化用户正文", async () => {
    mockFormat((t) => t);
    const { user } = await setup();
    await openSettingsCategory(user, "privacy");
    await user.click(screen.getByTestId("restore-last-input"));
    await user.click(screen.getByTestId("settings-done"));

    const input = screen.getByTestId("input-textarea");
    await user.type(input, "需要恢复的正文");
    // 等待防抖持久化将正文写入最后一次调用（开关立即持久化的空输入在先）
    await waitFor(
      () => {
        const calls = mocks.saveUserSettings.mock.calls as Array<
          [{ last_input?: string; restore_last_input?: boolean }]
        >;
        const match = calls.find((c) => c[0]?.last_input === "需要恢复的正文");
        expect(match).toBeDefined();
        expect(match?.[0]?.restore_last_input).toBe(true);
      },
      { timeout: 2000 },
    );
  });

  it("关闭 restore_last_input 会清空已保存的正文", async () => {
    mockFormat((t) => t);
    mocks.getUserSettings.mockResolvedValue({
      enabled: [],
      last_input: "之前保存的正文",
      theme: "system",
      font: "system",
      editor_font_size: "normal",
      ui_scale: "normal",
      notices: [],
      shortcuts: {
        enabled: true,
        bindings: {
          format_now: "CtrlOrCmd+Enter",
          copy_output: "CtrlOrCmd+Shift+KeyC",
          open_settings: "CtrlOrCmd+Comma",
        },
      },
      restore_last_input: true,
    });
    const { user } = await setup();
    // 开启状态下应恢复正文
    const input = screen.getByTestId("input-textarea");
    await waitFor(() => expect(input).toHaveValue("之前保存的正文"));

    // 关闭 restore_last_input
    await openSettingsCategory(user, "privacy");
    await user.click(screen.getByTestId("restore-last-input"));
    await waitFor(() => {
      const lastCall = mocks.saveUserSettings.mock.calls.at(-1)?.[0] as
        | { last_input?: string; restore_last_input?: boolean }
        | undefined;
      expect(lastCall?.restore_last_input).toBe(false);
      expect(lastCall?.last_input).toBe("");
    });
  });

  it("点击「清除已保存正文」按钮会关闭开关并清空正文", async () => {
    mockFormat((t) => t);
    mocks.getUserSettings.mockResolvedValue({
      enabled: [],
      old_input: "",
      theme: "system",
      font: "system",
      editor_font_size: "normal",
      ui_scale: "normal",
      notices: [],
      shortcuts: {
        enabled: true,
        bindings: {
          format_now: "CtrlOrCmd+Enter",
          copy_output: "CtrlOrCmd+Shift+KeyC",
          open_settings: "CtrlOrCmd+Comma",
        },
      },
      restore_last_input: true,
    });
    const { user } = await setup();
    await openSettingsCategory(user, "privacy");
    expect(screen.getByTestId("clear-saved-input")).toBeInTheDocument();
    await user.click(screen.getByTestId("clear-saved-input"));
    await waitFor(() => {
      const lastCall = mocks.saveUserSettings.mock.calls.at(-1)?.[0] as
        | { last_input?: string; restore_last_input?: boolean }
        | undefined;
      expect(lastCall?.restore_last_input).toBe(false);
      expect(lastCall?.last_input).toBe("");
    });
    // 按钮在开关关闭后应消失
    expect(screen.queryByTestId("clear-saved-input")).not.toBeInTheDocument();
  });

  it("加载时 restore_last_input 为 false 不恢复 last_input", async () => {
    mockFormat((t) => t);
    mocks.getUserSettings.mockResolvedValue({
      enabled: [],
      last_input: "不应恢复的正文",
      theme: "system",
      font: "system",
      editor_font_size: "normal",
      ui_scale: "normal",
      notices: [],
      shortcuts: {
        enabled: true,
        bindings: {
          format_now: "CtrlOrCmd+Enter",
          copy_output: "CtrlOrCmd+Shift+KeyC",
          open_settings: "CtrlOrCmd+Comma",
        },
      },
      restore_last_input: false,
    });
    await setup();
    const input = screen.getByTestId("input-textarea");
    // 等待可能的恢复 effect 完成
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(input).toHaveValue("");
  });
});

describe("主工具栏快捷预设与托盘同步", () => {
  it("演示模式下主工具栏预设选择器呈禁用态", async () => {
    await setup();
    const select = screen.getByTestId("preset-toolbar") as HTMLSelectElement;
    expect(select).toBeDisabled();
    expect(select.value).toBe("__custom__");
  });

  it("桌面模式下可在主工具栏切换内置与自定义预设，并在偏离预设时显示自定义态", async () => {
    mocks.isTauri.mockReturnValue(true);
    mockFormat((t) => `结果:${t}`);
    mocks.getPresets.mockResolvedValue([
      {
        key: "copywriting",
        name: "中文文案",
        description: "默认规则",
        selection: { mode: "defaults" },
        replacements: [],
        conversion: "none",
      },
      {
        key: "technical-docs",
        name: "技术文档",
        description: "技术规则",
        selection: { mode: "only", keys: ["rule-a", "rule-c"] },
        replacements: [],
        conversion: "none",
      },
    ]);
    mocks.getUserSettings.mockResolvedValue({
      enabled: ["rule-a", "rule-b"],
      last_input: "",
      theme: "system",
      font: "system",
      editor_font_size: "normal",
      ui_scale: "normal",
      notices: [],
      replacements: [],
      conversion: "none",
      user_presets: [
        {
          name: "我的规范",
          enabled: ["rule-b"],
          replacements: [{ from: "旧词", to: "新词", active: true }],
          conversion: "s2twp",
        },
      ],
      shortcuts: {
        enabled: true,
        bindings: {
          format_now: "CtrlOrCmd+Enter",
          copy_output: "CtrlOrCmd+Shift+KeyC",
          open_settings: "CtrlOrCmd+Comma",
        },
      },
      restore_last_input: false,
    });

    const { user } = await setup();
    const select = screen.getByTestId("preset-toolbar") as HTMLSelectElement;
    expect(select).toBeEnabled();
    expect(select.value).toBe("builtin:copywriting");

    await user.selectOptions(select, "user:我的规范");
    expect(select.value).toBe("user:我的规范");
    await waitFor(() => {
      const lastSaved = mocks.saveUserSettings.mock.calls.at(-1)?.[0] as
        | { enabled?: string[]; conversion?: string }
        | undefined;
      expect(lastSaved?.enabled).toEqual(["rule-b"]);
      expect(lastSaved?.conversion).toBe("s2twp");
    });
  });

  it("收到托盘同步事件后更新工具栏预设显示且不触发 saveUserSettings 回写", async () => {
    mocks.isTauri.mockReturnValue(true);
    mockFormat((t) => `结果:${t}`);
    let trayHandler: ((snapshot: import("@/lib/tauri").TraySyncedSettings) => void) | undefined;
    mocks.onSettingsSyncedFromTray.mockImplementation(async (handler) => {
      trayHandler = handler;
      return () => {};
    });
    mocks.getPresets.mockResolvedValue([
      {
        key: "copywriting",
        name: "中文文案",
        description: "默认规则",
        selection: { mode: "defaults" },
        replacements: [],
        conversion: "none",
      },
      {
        key: "technical-docs",
        name: "技术文档",
        description: "技术规则",
        selection: { mode: "only", keys: ["rule-a", "rule-c"] },
        replacements: [],
        conversion: "none",
      },
    ]);

    await setup();
    mocks.saveUserSettings.mockClear();
    const select = screen.getByTestId("preset-toolbar") as HTMLSelectElement;
    expect(select.value).toBe("builtin:copywriting");

    act(() => {
      trayHandler?.({
        enabled: ["rule-a", "rule-c"],
        replacements: [],
        conversion: "none",
      });
    });

    await waitFor(() => {
      expect(select.value).toBe("builtin:technical-docs");
    });
    expect(mocks.saveUserSettings).not.toHaveBeenCalled();

    // 偏离所有预设时显示“自定义”态
    act(() => {
      trayHandler?.({
        enabled: ["rule-c"],
        replacements: [],
        conversion: "none",
      });
    });
    await waitFor(() => {
      expect(select.value).toBe("__custom__");
    });
    expect(mocks.saveUserSettings).not.toHaveBeenCalled();
  });

  it("清空输入与复制并清空后可通过纯内存撤销按钮恢复，且不落盘历史栈", async () => {
    mockFormat((t) => `排版:${t}`);
    const setItemSpy = vi.spyOn(Storage.prototype, "setItem");
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    });

    const { user } = await setup();
    const textarea = screen.getByTestId("input-textarea") as HTMLTextAreaElement;
    const undoButton = screen.getByTestId("undo-input");
    expect(undoButton).toBeDisabled();

    // 输入内容后点击「清空输入」，再点击「撤销」恢复
    await user.type(textarea, "重要原文");
    await waitFor(() => expect(screen.getByTestId("output-scroller")).toHaveTextContent("排版:重要原文"));

    await user.click(screen.getByTestId("clear-input"));
    expect(textarea).toHaveValue("");
    expect(undoButton).toBeEnabled();

    await user.click(undoButton);
    expect(textarea).toHaveValue("重要原文");
    await waitFor(() => expect(screen.getByTestId("output-scroller")).toHaveTextContent("排版:重要原文"));

    // 点击「复制并清空」后同样可通过「撤销」恢复
    await user.click(screen.getByTestId("copy-and-clear"));
    await waitFor(() => expect(textarea).toHaveValue(""));
    expect(undoButton).toBeEnabled();

    await user.click(undoButton);
    expect(textarea).toHaveValue("重要原文");

    // 撤销栈纯驻留内存：绝不写入 localStorage，也绝不把正文写入 rules.yaml（隐私默认关闭）
    expect(setItemSpy).not.toHaveBeenCalled();
    for (const call of mocks.saveUserSettings.mock.calls) {
      const saved = call[0] as { last_input?: string };
      expect(saved.last_input).toBe("");
    }
    setItemSpy.mockRestore();
  });
});

describe("显式文件导入与导出", () => {
  it("演示模式下导入与导出文件按钮均呈禁用态", async () => {
    await setup();
    expect(screen.getByTestId("import-file")).toBeDisabled();
    expect(screen.getByTestId("export-file")).toBeDisabled();
  });

  it("桌面模式下导入文件会压入内存撤销栈，导出按钮随输出状态启用，取消对话框不报错", async () => {
    mocks.isTauri.mockReturnValue(true);
    mockFormat((t) => `排版:${t}`);
    mocks.importTextFile
      .mockResolvedValueOnce({ cancelled: true, content: null, fileName: null })
      .mockResolvedValueOnce({ cancelled: false, content: "导入的新正文", fileName: "draft.md" });
    mocks.exportTextFile
      .mockResolvedValueOnce({ cancelled: true, fileName: null })
      .mockResolvedValueOnce({ cancelled: false, fileName: "formatted.md" });

    const { user } = await setup();
    const textarea = screen.getByTestId("input-textarea") as HTMLTextAreaElement;
    const importBtn = screen.getByTestId("import-file");
    const exportBtn = screen.getByTestId("export-file");
    expect(importBtn).toBeEnabled();
    expect(exportBtn).toBeDisabled();

    // 先输入一段原有内容
    await user.type(textarea, "原始草稿");
    await waitFor(() => expect(screen.getByTestId("output-scroller")).toHaveTextContent("排版:原始草稿"));
    expect(exportBtn).toBeEnabled();

    // 取消导入：不改变输入，也不显示提示或错误
    await user.click(importBtn);
    expect(textarea).toHaveValue("原始草稿");
    expect(screen.queryByTestId("file-transfer-notice")).toBeNull();

    // 确认导入：更新正文、展示导入提示，并可通过「撤销」恢复原始草稿
    await user.click(importBtn);
    await waitFor(() => expect(textarea).toHaveValue("导入的新正文"));
    await waitFor(() => expect(screen.getByTestId("output-scroller")).toHaveTextContent("排版:导入的新正文"));
    expect(screen.getByTestId("file-transfer-notice")).toHaveTextContent("已导入文件：draft.md");

    // 取消导出与成功导出
    await user.click(exportBtn);
    expect(mocks.exportTextFile).toHaveBeenCalledWith("排版:导入的新正文");
    await user.click(exportBtn);
    await waitFor(() =>
      expect(screen.getByTestId("file-transfer-notice")).toHaveTextContent("已导出文件：formatted.md"),
    );

    // 点击撤销恢复导入前的原始草稿
    const undoBtn = screen.getByTestId("undo-input");
    expect(undoBtn).toBeEnabled();
    await user.click(undoBtn);
    expect(textarea).toHaveValue("原始草稿");
  });

  it("桌面模式下拖拽悬停展示高亮遮罩，拖放成功联动撤销栈，拖放失败保留原有正文", async () => {
    mocks.isTauri.mockReturnValue(true);
    mockFormat((t) => `排版:${t}`);

    let hoverHandler: ((payload: import("@/lib/tauri").FileDragHoverPayload) => void) | null = null;
    let dropHandler: ((payload: import("@/lib/tauri").FileDropResultPayload) => void) | null = null;
    mocks.onFileDragHover.mockImplementation(async (handler) => {
      hoverHandler = handler;
      return () => {};
    });
    mocks.onFileDropResult.mockImplementation(async (handler) => {
      dropHandler = handler;
      return () => {};
    });

    const { user } = await setup();
    const textarea = screen.getByTestId("input-textarea") as HTMLTextAreaElement;
    await user.type(textarea, "拖放前的原始正文");
    await waitFor(() => expect(hoverHandler).not.toBeNull());
    await waitFor(() => expect(dropHandler).not.toBeNull());

    // 拖拽进入显示遮罩，离开隐藏遮罩
    act(() => {
      hoverHandler?.({ dragging: true });
    });
    expect(screen.getByTestId("file-drag-overlay")).toBeInTheDocument();

    act(() => {
      hoverHandler?.({ dragging: false });
    });
    expect(screen.queryByTestId("file-drag-overlay")).toBeNull();

    // 拖放失败（如多文件拒绝）仅展示错误提示，绝不清空原有正文
    act(() => {
      hoverHandler?.({ dragging: true });
      dropHandler?.({
        ok: false,
        content: null,
        fileName: null,
        errorCode: "file_path_unsafe",
        errorMessage: "一次仅支持拖入单个纯文本文件。",
      });
    });
    expect(screen.queryByTestId("file-drag-overlay")).toBeNull();
    expect(textarea).toHaveValue("拖放前的原始正文");
    expect(screen.getByTestId("file-transfer-notice")).toHaveTextContent(
      "一次仅支持拖入单个纯文本文件。",
    );

    // 拖放成功：更新正文、展示文件名提示，并可通过「撤销」恢复拖放前正文
    act(() => {
      dropHandler?.({
        ok: true,
        content: "拖入的新文档内容",
        fileName: "dropped.md",
        errorCode: null,
        errorMessage: null,
      });
    });
    await waitFor(() => expect(textarea).toHaveValue("拖入的新文档内容"));
    expect(screen.getByTestId("file-transfer-notice")).toHaveTextContent("已导入文件：dropped.md");

    const undoBtn = screen.getByTestId("undo-input");
    expect(undoBtn).toBeEnabled();
    await user.click(undoBtn);
    expect(textarea).toHaveValue("拖放前的原始正文");
  });
});
