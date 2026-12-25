import { renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => {
  const rules = [
    { key: "rule-a", section: "空格", name: "规则 A", disputed: false, default: true },
    { key: "rule-b", section: "空格", name: "规则 B", disputed: false, default: false },
  ];

  const formatter = {
    output: "格式化结果",
    outcome: {
      text: "格式化结果",
      ruleHits: [{ key: "rule-a", count: 2 }],
      requestHits: { replacements: 1, conversion: 0 },
      totalChanges: 3,
      diff: null as { op: "equal" | "insert" | "delete"; text: string }[] | null,
      diffSkipped: null as "tooLarge" | "timeout" | "demo" | null,
    },
    error: null,
    isFormatting: false,
    lastFormatDuration: 12,
    scheduleFormat: vi.fn(),
    cancelFormat: vi.fn(),
    clearOutput: vi.fn(),
    clearError: vi.fn(),
    reportError: vi.fn(),
  };
  const persistence = {
    settingsStatus: "idle" as const,
    settingsError: null,
    persistSettings: vi.fn(),
    schedulePersist: vi.fn(),
    cancelScheduledPersist: vi.fn(),
  };
  const input = {
    input: "当前输入",
    setInput: vi.fn(),
    onInputChange: vi.fn(),
    canUndo: false,
    historyCount: 0,
    recordClearSnapshot: vi.fn(),
    onUndoInput: vi.fn(() => false),
  };
  const clear = {
    cleared: false,
    clear: vi.fn(),
  };
  const clipboard = {
    copied: false,
    copy: vi.fn(async () => true),
  };
  const actions = {
    onToggleRule: vi.fn(),
    onSetAll: vi.fn(),
    onResetDefaults: vi.fn(),
    onThemeChange: vi.fn(),
    onFollowSystemChange: vi.fn(),
    onFontChange: vi.fn(),
    onResetFont: vi.fn(),
    onEditorFontSizeChange: vi.fn(),
    onUiScaleChange: vi.fn(),
    onShortcutsEnabledChange: vi.fn(),
    onSaveShortcutBinding: vi.fn(),
    onResetShortcuts: vi.fn(),
    onReplacementsChange: vi.fn(),
    onConversionChange: vi.fn(),
    onApplyPreset: vi.fn(),
    onSaveUserPreset: vi.fn(),
    onDeleteUserPreset: vi.fn(),
    onImportUserPresets: vi.fn(),
  };

  return {
    rules,
    formatter,
    persistence,
    input,
    clear,
    clipboard,
    actions,
    dialog: {
      open: false,
      triggerRef: { current: null },
      onOpenChange: vi.fn(),
    },
    settings: {
      buildCapabilities: { simplifiedTradConversion: true },
      enabled: ["rule-a"],
      setEnabled: vi.fn(),
      theme: "system" as const,
      setTheme: vi.fn(),
      font: "system" as const,
      setFont: vi.fn(),
      editorFontSize: "normal" as const,
      setEditorFontSize: vi.fn(),
      uiScale: "normal" as const,
      setUiScale: vi.fn(),
      outputMode: "realtime" as import("@/lib/tauri").OutputMode,
      setOutputMode: vi.fn(),
      layoutMode: "auto" as const,
      setLayoutMode: vi.fn(),
      shortcutsEnabled: true,
      setShortcutsEnabled: vi.fn(),
      shortcutBindings: {
        format_now: "CtrlOrCmd+Enter",
        copy_output: "CtrlOrCmd+Shift+KeyC",
        open_settings: "CtrlOrCmd+Comma",
      },
      setShortcutBindings: vi.fn(),
      replacements: [] as { from: string; to: string; active: boolean }[],
      setReplacements: vi.fn(),
      conversion: "none" as import("@/lib/tauri").CharacterConversion,
      setConversion: vi.fn(),
      settingsLoadNotices: [],
      settingsPath: null,
      appVersion: "0.5.0-test",
      isHydrated: vi.fn(() => true),
      loadSettings: vi.fn(),
      restoreLastInput: false,
      setRestoreLastInput: vi.fn(),
      userPresets: [] as import("@/lib/tauri").UserPreset[],
      setUserPresets: vi.fn(),
      presets: [],
    },
    catalogPresets: [] as import("@/lib/tauri").Preset[],
    catalogOptions: undefined as unknown,
    loaderOptions: undefined as unknown,
    inputOptions: undefined as unknown,
    clearOptions: undefined as unknown,
    isTauri: vi.fn(() => false),
    onSettingsSyncedFromTray: vi.fn(
      async (_handler: (snapshot: import("@/lib/tauri").TraySyncedSettings) => void) => () => {},
    ),
    shortcutOptions: undefined as unknown,
  };
});

vi.mock("@/lib/tauri", () => ({
  isTauri: mocks.isTauri,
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
  onFileDragHover: vi.fn(async () => () => {}),
  onFileDropResult: vi.fn(async () => () => {}),
}));

vi.mock("./useClearFeedback", () => ({
  useClearFeedback: (options: unknown) => {
    mocks.clearOptions = options;
    return mocks.clear;
  },
}));

vi.mock("./useClipboardStatus", () => ({
  useClipboardStatus: () => mocks.clipboard,
}));

vi.mock("./useFormatter", () => ({
  useFormatter: () => mocks.formatter,
}));

vi.mock("./useInputFormatting", () => ({
  useInputFormatting: (options: unknown) => {
    mocks.inputOptions = options;
    return mocks.input;
  },
}));

vi.mock("./useRuleCatalog", () => ({
  useRuleCatalog: (options: unknown) => {
    mocks.catalogOptions = options;
    return { rules: mocks.rules, presets: mocks.catalogPresets };
  },
}));

vi.mock("./useSettingsActions", () => ({
  useSettingsActions: () => mocks.actions,
}));

vi.mock("./useSettingsDialog", () => ({
  useSettingsDialog: () => mocks.dialog,
}));

vi.mock("./useSettingsLoader", () => ({
  useSettingsLoader: (options: unknown) => {
    mocks.loaderOptions = options;
    return mocks.settings;
  },
}));

vi.mock("./useSettingsPersistence", () => ({
  useSettingsPersistence: () => mocks.persistence,
}));

vi.mock("./useShortcuts", () => ({
  useShortcuts: (options: unknown) => {
    mocks.shortcutOptions = options;
  },
}));

vi.mock("./useThemeAndFont", () => ({
  useThemeAndFont: vi.fn(),
}));

vi.mock("./useWindowControls", () => ({
  useWindowControls: () => ({
    onMinimize: vi.fn(async () => {}),
    onToggleMaximize: vi.fn(async () => {}),
    onClose: vi.fn(async () => {}),
    onHeaderMouseDown: vi.fn(),
  }),
}));

import { useAppController } from "./useAppController";

describe("useAppController", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.catalogOptions = undefined;
    mocks.loaderOptions = undefined;
    mocks.inputOptions = undefined;
    mocks.clearOptions = undefined;
    mocks.shortcutOptions = undefined;
    mocks.catalogPresets = [];
    mocks.settings.enabled = ["rule-a"];
    mocks.settings.replacements = [];
    mocks.settings.conversion = "none";
    mocks.settings.outputMode = "realtime";
    mocks.settings.userPresets = [];
    mocks.isTauri.mockReturnValue(false);
    mocks.onSettingsSyncedFromTray.mockImplementation(async () => () => {});
  });

  it("连接设置恢复、输入格式化和设置保存调度", () => {
    const { result } = renderHook(() => useAppController());
    const catalogOptions = mocks.catalogOptions as {
      loadSettings: (rules: typeof mocks.rules, defaults: string[]) => Promise<void>;
    };
    const inputOptions = mocks.inputOptions as {
      scheduleFormat: typeof mocks.formatter.scheduleFormat;
      schedulePersist: typeof mocks.persistence.schedulePersist;
    };

    expect(catalogOptions.loadSettings).toBe(mocks.settings.loadSettings);
    expect(inputOptions.scheduleFormat).toBe(mocks.formatter.scheduleFormat);
    // schedulePersist 被 controller 包装用于隐私归一化（关闭恢复时强制清空 last_input），
    // 因此检查包装行为而非引用相等：输入触发持久化后，底层收到的 patch 应被归一化。
    const capturedSchedulePersist = inputOptions.schedulePersist as (patch: Partial<unknown>) => void;
    capturedSchedulePersist({ last_input: "应被清除" });
    expect((mocks.persistence.schedulePersist as ReturnType<typeof vi.fn>).mock.calls[0][0]).toMatchObject({
      last_input: "",
    });

    expect(result.current.settingsDialogProps.enabled).toEqual(["rule-a"]);
    expect(result.current.settingsDialogProps.rules).toBe(mocks.rules);
  });

  it("把设置恢复回调接到输入状态和立即格式化", () => {
    renderHook(() => useAppController());

    const loader = mocks.loaderOptions as {
      onRestoreInput: (
        input: string,
        enabled: string[],
        replacements: { from: string; to: string; active: boolean }[],
        conversion: import("@/lib/tauri").CharacterConversion,
      ) => void;
    };
    loader.onRestoreInput("恢复的内容", ["rule-a", "rule-b"], [], "none");

    expect(mocks.input.setInput).toHaveBeenCalledWith("恢复的内容");
    expect(mocks.formatter.scheduleFormat).toHaveBeenCalledWith(
      "恢复的内容",
      ["rule-a", "rule-b"],
      undefined,
      { replacements: [], conversion: "none" },
    );
  });

  it("快捷键立即排版携带当前替换和转换设置", () => {
    mocks.settings.replacements = [{ from: "A", to: "甲", active: true }];
    mocks.settings.conversion = "s2t";
    renderHook(() => useAppController());

    const shortcuts = mocks.shortcutOptions as {
      onFormatNow: () => void;
    };
    shortcuts.onFormatNow();

    expect(mocks.formatter.scheduleFormat).toHaveBeenCalledWith(
      "当前输入",
      ["rule-a"],
      0,
      { replacements: [{ from: "A", to: "甲", active: true }], conversion: "s2t" },
    );
  });

  it("清空时清理输出并防抖保存空输入", () => {
    const { result } = renderHook(() => useAppController());
    const clearOptions = mocks.clearOptions as {
      clearInput: () => void;
      clearOutput: () => void;
      cancelFormat: () => void;
      clearError: () => void;
      persistEmptyInput: () => void;
    };

    clearOptions.clearInput();
    clearOptions.clearOutput();
    clearOptions.cancelFormat();
    clearOptions.clearError();
    clearOptions.persistEmptyInput();

    expect(mocks.input.setInput).toHaveBeenCalledWith("");
    expect(mocks.formatter.clearOutput).toHaveBeenCalledOnce();
    expect(mocks.formatter.cancelFormat).toHaveBeenCalledOnce();
    expect(mocks.formatter.clearError).toHaveBeenCalledOnce();
    expect(mocks.persistence.schedulePersist).toHaveBeenCalledWith({
      enabled: ["rule-a"],
      restore_last_input: false,
      last_input: "",
    });
    expect(result.current.onClear).toBe(mocks.clear.clear);
  });

  it("浏览器环境标记为演示模式", () => {
    const { result } = renderHook(() => useAppController());

    expect(result.current.isDemoMode).toBe(true);
    expect(mocks.isTauri).toHaveBeenCalled();
  });

  it("复制并清空仅在复制成功后触发清空", async () => {
    const { result } = renderHook(() => useAppController());

    await result.current.copyAndClear();
    expect(mocks.clipboard.copy).toHaveBeenCalledOnce();
    expect(mocks.clear.clear).toHaveBeenCalledOnce();

    mocks.clipboard.copy.mockResolvedValueOnce(false);
    mocks.clear.clear.mockClear();
    await result.current.copyAndClear();
    expect(mocks.clear.clear).not.toHaveBeenCalled();
  });

  it("透出命中统计并在桌面端开启差异高亮时主动请求 diff", () => {
    window.localStorage.removeItem("ccw-formatter-diff-highlight");
    mocks.isTauri.mockReturnValue(true);
    const { result } = renderHook(() => useAppController());

    expect(result.current.ruleHits).toEqual([{ key: "rule-a", count: 2 }]);
    expect(result.current.requestHits).toEqual({ replacements: 1, conversion: 0 });
    expect(result.current.totalChanges).toBe(3);
    expect(result.current.diffHighlight).toBe(false);

    result.current.onToggleDiffHighlight();
    expect(mocks.formatter.scheduleFormat).toHaveBeenCalledWith(
      "当前输入",
      ["rule-a"],
      0,
      {
        replacements: mocks.settings.replacements,
        conversion: mocks.settings.conversion,
        includeDiff: true,
      },
    );
  });

  it("收到托盘预设同步事件后仅更新内存状态并重排，取消旧防抖保存且绝不触发回写", async () => {
    mocks.isTauri.mockReturnValue(true);
    let capturedHandler: ((snapshot: import("@/lib/tauri").TraySyncedSettings) => void) | undefined;
    mocks.onSettingsSyncedFromTray.mockImplementation(async (handler) => {
      capturedHandler = handler;
      return () => {};
    });

    renderHook(() => useAppController());
    expect(mocks.onSettingsSyncedFromTray).toHaveBeenCalledOnce();
    expect(capturedHandler).toBeDefined();

    capturedHandler!({
      enabled: ["rule-a", "rule-b"],
      replacements: [{ from: "旧", to: "新", active: true }],
      conversion: "s2twp",
    });

    expect(mocks.persistence.cancelScheduledPersist).toHaveBeenCalledOnce();
    expect(mocks.settings.setEnabled).toHaveBeenCalledWith(["rule-a", "rule-b"]);
    expect(mocks.settings.setReplacements).toHaveBeenCalledWith([
      { from: "旧", to: "新", active: true },
    ]);
    expect(mocks.settings.setConversion).toHaveBeenCalledWith("s2twp");
    expect(mocks.formatter.scheduleFormat).toHaveBeenCalledWith(
      "当前输入",
      ["rule-a", "rule-b"],
      0,
      {
        replacements: [{ from: "旧", to: "新", active: true }],
        conversion: "s2twp",
      },
    );
    expect(mocks.persistence.persistSettings).not.toHaveBeenCalled();
    expect(mocks.persistence.schedulePersist).not.toHaveBeenCalled();
  });

  it("手动模式下收到托盘同步事件仅更新内存态而不自动重排或回写", () => {
    mocks.isTauri.mockReturnValue(true);
    mocks.settings.outputMode = "manual";
    let capturedHandler: ((snapshot: import("@/lib/tauri").TraySyncedSettings) => void) | undefined;
    mocks.onSettingsSyncedFromTray.mockImplementation(async (handler) => {
      capturedHandler = handler;
      return () => {};
    });

    renderHook(() => useAppController());
    capturedHandler!({
      enabled: ["rule-b"],
      replacements: [],
      conversion: "none",
    });

    expect(mocks.persistence.cancelScheduledPersist).toHaveBeenCalledOnce();
    expect(mocks.settings.setEnabled).toHaveBeenCalledWith(["rule-b"]);
    expect(mocks.formatter.scheduleFormat).not.toHaveBeenCalled();
    expect(mocks.persistence.persistSettings).not.toHaveBeenCalled();
  });

  it("工具栏快捷预设能识别当前预设并在切换时复用 onApplyPreset", () => {
    const builtinPreset: import("@/lib/tauri").Preset = {
      key: "copywriting",
      name: "中文文案",
      description: "默认",
      selection: { mode: "defaults" },
      replacements: [],
      conversion: "none",
    };
    const userPreset: import("@/lib/tauri").UserPreset = {
      name: "公文校对",
      enabled: ["rule-b"],
      replacements: [{ from: "A", to: "B", active: true }],
      conversion: "none",
    };
    mocks.catalogPresets = [builtinPreset];
    mocks.settings.userPresets = [userPreset];

    const { result } = renderHook(() => useAppController());
    expect(result.current.activePresetValue).toBe("builtin:copywriting");

    result.current.onQuickPresetChange("user:公文校对");
    expect(mocks.actions.onApplyPreset).toHaveBeenCalledWith({
      key: "user:公文校对",
      name: "公文校对",
      description: "自定义预设（1 条规则）",
      selection: { mode: "only", keys: ["rule-b"] },
      replacements: [{ from: "A", to: "B", active: true }],
      conversion: "none",
    });
  });
});