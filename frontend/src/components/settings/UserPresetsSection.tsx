import { useState } from "react";

import { Button } from "@/components/ui/button";
import { isTauri, validateUserPresetName, type Preset, type UserPreset } from "@/lib/tauri";

interface UserPresetsSectionProps {
  userPresets?: UserPreset[];
  onApplyPreset: (preset: Preset) => void;
  onSaveUserPreset?: (name: string) => void;
  onDeleteUserPreset?: (name: string) => void;
}

/** 用户自定义预设列表与保存入口。 */
export function UserPresetsSection({
  userPresets = [],
  onApplyPreset,
  onSaveUserPreset,
  onDeleteUserPreset,
}: UserPresetsSectionProps) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const demoMode = !isTauri();

  const handleSave = async () => {
    setError(null);
    if (demoMode) {
      setError("演示模式不提供自定义预设（需桌面版 Rust 校验）。");
      return;
    }
    try {
      const normalized = await validateUserPresetName(
        name,
        userPresets.map((preset) => preset.name),
      );
      onSaveUserPreset?.(normalized);
      setName("");
    } catch (cause) {
      const message =
        typeof cause === "object" && cause !== null && "message" in cause && typeof (cause as { message: unknown }).message === "string"
          ? (cause as { message: string }).message
          : "预设名称无效。";
      setError(message);
    }
  };

  return (
    <div className="space-y-2 border-t pt-3" data-testid="user-presets-section">
      <div className="flex items-center justify-between gap-2">
        <h4 className="text-xs font-semibold text-muted-foreground">我的预设</h4>
        <span className="text-xs text-muted-foreground">{userPresets.length}/20</span>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <input
          value={name}
          onChange={(event) => {
            setName(event.target.value);
            if (error) setError(null);
          }}
          placeholder="输入预设名称（1–32 字符）"
          disabled={demoMode}
          aria-label="自定义预设名称"
          data-testid="user-preset-name-input"
          className="h-9 min-w-44 flex-1 rounded-md border border-input bg-background px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60"
        />
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={demoMode || userPresets.length >= 20}
          onClick={() => void handleSave()}
          data-testid="user-preset-save"
        >
          保存当前为预设
        </Button>
      </div>

      {demoMode && (
        <p className="text-xs text-muted-foreground" data-testid="user-preset-demo-hint">
          演示模式不提供自定义预设（需桌面版 Rust 校验）
        </p>
      )}
      {error && (
        <p className="text-xs text-destructive" role="alert" data-testid="user-preset-error">
          {error}
        </p>
      )}

      {userPresets.length === 0 ? (
        <p className="text-xs text-muted-foreground" data-testid="user-presets-empty">
          暂无自定义预设。
        </p>
      ) : (
        <div className="space-y-2" data-testid="user-preset-list">
          {userPresets.map((preset) => (
            <div
              key={preset.name}
              className="flex items-center gap-3 rounded-md border p-3"
              data-testid={`user-preset-item-${preset.name}`}
            >
              <div className="min-w-0 flex-1">
                <div className="truncate text-sm font-medium">{preset.name}</div>
                <p className="mt-0.5 text-xs text-muted-foreground">
                  {preset.enabled.length} 条规则 · {preset.replacements.length} 条替换
                </p>
              </div>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() =>
                  onApplyPreset({
                    key: `user:${preset.name}`,
                    name: preset.name,
                    description: `自定义预设（${preset.enabled.length} 条规则）`,
                    selection: { mode: "only", keys: preset.enabled },
                    replacements: preset.replacements,
                    conversion: preset.conversion,
                  })
                }
                data-testid={`user-preset-apply-${preset.name}`}
              >
                应用
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => onDeleteUserPreset?.(preset.name)}
                data-testid={`user-preset-delete-${preset.name}`}
              >
                删除
              </Button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
