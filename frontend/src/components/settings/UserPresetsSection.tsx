import { useState } from "react";

import { Button } from "@/components/ui/button";
import {
  exportUserPresetsJson,
  importUserPresetsJson,
  isTauri,
  validateUserPresetName,
  type Preset,
  type UserPreset,
} from "@/lib/tauri";

interface UserPresetsSectionProps {
  userPresets?: UserPreset[];
  onApplyPreset: (preset: Preset) => void;
  onSaveUserPreset?: (name: string) => void;
  onDeleteUserPreset?: (name: string) => void;
  onImportUserPresets?: (mergedPresets: UserPreset[]) => void;
}

function extractErrorMessage(cause: unknown, fallback: string): string {
  return typeof cause === "object" &&
    cause !== null &&
    "message" in cause &&
    typeof (cause as { message: unknown }).message === "string"
    ? (cause as { message: string }).message
    : fallback;
}

/** 用户自定义预设列表、保存及 JSON 导入导出入口。 */
export function UserPresetsSection({
  userPresets = [],
  onApplyPreset,
  onSaveUserPreset,
  onDeleteUserPreset,
  onImportUserPresets,
}: UserPresetsSectionProps) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [importJson, setImportJson] = useState("");
  const demoMode = !isTauri();

  const handleSave = async () => {
    setError(null);
    setNotice(null);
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
      setError(extractErrorMessage(cause, "预设名称无效。"));
    }
  };

  const handleExportPresets = async (targets: UserPreset[], label: string) => {
    setError(null);
    setNotice(null);
    if (demoMode) {
      setError("演示模式不支持导出预设 JSON（需桌面版）。");
      return;
    }
    try {
      const json = await exportUserPresetsJson(targets);
      if (!navigator.clipboard?.writeText) {
        setError("当前环境无法访问剪贴板，请稍后重试。");
        return;
      }
      await navigator.clipboard.writeText(json);
      setNotice(`已复制${label}到剪贴板（仅含预设定义，不含正文）。`);
    } catch (cause) {
      setError(extractErrorMessage(cause, "导出预设 JSON 失败。"));
    }
  };

  const handleImportSubmit = async () => {
    setError(null);
    setNotice(null);
    if (demoMode) {
      setError("演示模式不支持导入预设 JSON（需桌面版 Rust 校验）。");
      return;
    }
    try {
      const result = await importUserPresetsJson(importJson, userPresets);
      if (result.importedNames.length === 0) {
        const conflicts = result.skippedConflicts.join("、");
        setError(
          conflicts
            ? `未导入任何预设：以下预设与现有预设重名（已跳过，未覆盖）：${conflicts}`
            : "未导入任何预设。",
        );
        return;
      }
      onImportUserPresets?.(result.presets);
      const parts = [`已导入 ${result.importedNames.length} 条预设`];
      if (result.skippedConflicts.length > 0) {
        parts.push(`跳过重名预设（未覆盖）：${result.skippedConflicts.join("、")}`);
      }
      if (result.droppedUnknownRules > 0) {
        parts.push(`已忽略 ${result.droppedUnknownRules} 条未知规则`);
      }
      setNotice(`${parts.join("；")}。`);
      setImportJson("");
      setImportOpen(false);
    } catch (cause) {
      setError(extractErrorMessage(cause, "预设 JSON 导入失败，请检查格式后重试。"));
    }
  };

  return (
    <div className="space-y-2 border-t pt-3" data-testid="user-presets-section">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h4 className="text-xs font-semibold text-muted-foreground">我的预设</h4>
        <div className="flex items-center gap-2">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={demoMode || userPresets.length === 0}
            onClick={() => void handleExportPresets(userPresets, `全部 ${userPresets.length} 条预设 JSON`)}
            data-testid="user-preset-export-all"
          >
            复制全部 JSON
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={demoMode}
            onClick={() => {
              setError(null);
              setNotice(null);
              setImportOpen((prev) => !prev);
            }}
            data-testid="user-preset-import-toggle"
          >
            {importOpen ? "收起导入" : "导入 JSON"}
          </Button>
          <span className="text-xs text-muted-foreground">{userPresets.length}/20</span>
        </div>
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

      {importOpen && !demoMode && (
        <div className="space-y-2 rounded-md border bg-muted/20 p-3" data-testid="user-preset-import-panel">
          <p className="text-xs text-muted-foreground">
            粘贴 CopyPolish 导出的预设 JSON（同名预设将跳过，不覆盖现有预设）：
          </p>
          <textarea
            value={importJson}
            onChange={(event) => {
              setImportJson(event.target.value);
              if (error) setError(null);
            }}
            rows={4}
            placeholder='{"version": 1, "presets": [...]}'
            aria-label="预设 JSON 内容"
            data-testid="user-preset-import-input"
            className="w-full rounded-md border border-input bg-background p-2 font-mono text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <div className="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => {
                setImportOpen(false);
                setImportJson("");
                setError(null);
              }}
              data-testid="user-preset-import-cancel"
            >
              取消
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={importJson.trim().length === 0}
              onClick={() => void handleImportSubmit()}
              data-testid="user-preset-import-confirm"
            >
              确认导入
            </Button>
          </div>
        </div>
      )}

      {demoMode && (
        <p className="text-xs text-muted-foreground" data-testid="user-preset-demo-hint">
          演示模式不提供自定义预设（需桌面版 Rust 校验）
        </p>
      )}
      {notice && (
        <p className="text-xs text-emerald-700 dark:text-emerald-300" role="status" data-testid="user-preset-notice">
          {notice}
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
              className="flex items-center gap-2 rounded-md border p-3"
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
                disabled={demoMode}
                onClick={() => void handleExportPresets([preset], `预设「${preset.name}」JSON`)}
                data-testid={`user-preset-export-${preset.name}`}
              >
                复制 JSON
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
