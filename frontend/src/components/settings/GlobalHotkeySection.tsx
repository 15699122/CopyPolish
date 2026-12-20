import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";
import {
  comboFromEvent,
  formatComboForDisplay,
  serializeCombo,
  validateGlobalHotkeyBinding,
} from "@/lib/shortcuts";
import {
  DEFAULT_GLOBAL_HOTKEY_SETTINGS,
  type DesktopRuntimeStatus,
  type GlobalHotkeySettings,
  type Preset,
  type ShortcutBindings,
  type UserPreset,
} from "@/lib/tauri";

interface GlobalHotkeySectionProps {
  globalHotkey: GlobalHotkeySettings;
  shortcutsEnabled: boolean;
  shortcutBindings: ShortcutBindings;
  presets: Preset[];
  userPresets: UserPreset[];
  runtimeStatus: DesktopRuntimeStatus;
  isDemoMode: boolean;
  onChange: (next: GlobalHotkeySettings) => void;
}

function runtimeStatusText(status: DesktopRuntimeStatus): string | null {
  switch (status.hotkeyStatus) {
    case "active":
      return status.hotkeyBinding
        ? `全局热键已生效：${formatComboForDisplay(status.hotkeyBinding)}`
        : "全局热键已生效";
    case "failed":
    case "unsupported":
      return status.hotkeyError ?? "全局热键当前不可用。";
    case "disabled":
    default:
      return null;
  }
}

/** 显式全局剪贴板排版热键设置区块（放入「快捷键」分类）。 */
export function GlobalHotkeySection({
  globalHotkey,
  shortcutsEnabled,
  shortcutBindings,
  presets = [],
  userPresets = [],
  runtimeStatus,
  isDemoMode,
  onChange,
}: GlobalHotkeySectionProps) {
  const [recording, setRecording] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);

  const controlsDisabled = isDemoMode || !globalHotkey.enabled;
  const statusLine = runtimeStatusText(runtimeStatus);

  function onRecordKeyDown(event: React.KeyboardEvent<HTMLButtonElement>) {
    if (event.key === "Escape") {
      event.stopPropagation();
      setRecording(false);
      setFeedback(null);
      return;
    }
    const combo = comboFromEvent(event.nativeEvent);
    if (!combo) return;
    event.preventDefault();
    event.stopPropagation();
    const binding = serializeCombo(combo);
    const error = validateGlobalHotkeyBinding(
      binding,
      shortcutsEnabled ? shortcutBindings : undefined,
    );
    if (error) {
      setFeedback(error);
      return;
    }
    setRecording(false);
    setFeedback(`已将全局热键设为 ${formatComboForDisplay(binding)}`);
    onChange({ ...globalHotkey, binding });
  }

  return (
    <section
      className="space-y-2.5 border-t pt-5"
      data-testid="global-hotkey-settings"
      aria-label="全局剪贴板排版热键"
    >
      <div className="space-y-1">
        <h3 className="text-sm font-semibold">全局剪贴板排版热键</h3>
        <p className="text-xs text-muted-foreground">
          仅在按下热键或点击托盘菜单时读取一次剪贴板，绝不后台监听；剪贴板为空、非文本、超过 1 MiB 或无改动时不覆盖。
        </p>
      </div>

      {isDemoMode && (
        <p
          className="rounded-md border border-dashed px-3 py-2 text-xs text-muted-foreground"
          data-testid="global-hotkey-demo-notice"
        >
          全局热键与系统托盘仅在桌面版可用，浏览器演示模式不可用。
        </p>
      )}

      <div className="flex w-fit items-center gap-2 rounded-md px-2 py-1.5 transition-colors hover:bg-accent">
        <Checkbox
          id="global-hotkey-toggle"
          checked={globalHotkey.enabled}
          disabled={isDemoMode}
          onCheckedChange={(checked) => {
            setRecording(false);
            setFeedback(null);
            onChange({ ...globalHotkey, enabled: checked === true });
          }}
          data-testid="global-hotkey-toggle"
        />
        <Label htmlFor="global-hotkey-toggle" className="cursor-pointer text-sm">
          启用全局剪贴板排版热键
        </Label>
      </div>

      <div className={cn("space-y-2.5", controlsDisabled && "opacity-50")}>
        <div className="flex items-center justify-between gap-3 rounded-md border p-2.5">
          <span className="min-w-0 truncate text-sm">触发组合键</span>
          <span className="flex shrink-0 items-center gap-2">
            <kbd
              className="rounded border bg-muted px-2 py-0.5 font-mono text-xs"
              data-testid="global-hotkey-value"
            >
              {formatComboForDisplay(globalHotkey.binding)}
            </kbd>
            <Button
              variant="ghost"
              size="sm"
              disabled={controlsDisabled}
              data-testid="global-hotkey-edit"
              onKeyDown={onRecordKeyDown}
              onClick={() => {
                setRecording(true);
                setFeedback(null);
              }}
            >
              {recording ? "请按下新组合键（Esc 取消）" : "修改"}
            </Button>
          </span>
        </div>

        <label className="block space-y-1.5">
          <span className="text-xs font-medium text-muted-foreground">目标规则配置</span>
          <select
            value={globalHotkey.target}
            disabled={controlsDisabled}
            onChange={(event) => onChange({ ...globalHotkey, target: event.target.value })}
            data-testid="global-hotkey-target-select"
            aria-label="全局热键目标规则配置"
            className="h-9 w-full rounded-md border border-input bg-background px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed"
          >
            <option value="current">当前规则配置</option>
            {presets.length > 0 && (
              <optgroup label="内置预设">
                {presets.map((preset) => (
                  <option key={preset.key} value={preset.key}>
                    {preset.name}
                  </option>
                ))}
              </optgroup>
            )}
            {userPresets.length > 0 && (
              <optgroup label="自定义预设">
                {userPresets.map((preset) => (
                  <option key={`user:${preset.name}`} value={`user:${preset.name}`}>
                    {preset.name}
                  </option>
                ))}
              </optgroup>
            )}
          </select>
        </label>
      </div>

      <div className="space-y-1 text-xs" aria-live="polite" data-testid="global-hotkey-status">
        {feedback && <p className="text-muted-foreground">{feedback}</p>}
        {!isDemoMode && statusLine && (
          <p
            className={
              runtimeStatus.hotkeyStatus === "active"
                ? "text-green-700 dark:text-green-400"
                : "text-amber-700 dark:text-amber-400"
            }
          >
            {statusLine}
          </p>
        )}
      </div>

      <Button
        variant="ghost"
        size="sm"
        disabled={controlsDisabled}
        data-testid="reset-global-hotkey"
        onClick={() => {
          setRecording(false);
          setFeedback("已恢复默认全局热键");
          onChange({ ...globalHotkey, binding: DEFAULT_GLOBAL_HOTKEY_SETTINGS.binding });
        }}
      >
        恢复默认全局热键
      </Button>
    </section>
  );
}
