import { useCallback } from "react";

import type {
  CharacterConversion,
  Preset,
  ReplacementPair,
  Rule,
  UserPreset,
  UserSettings,
} from "@/lib/tauri";

export interface UseRuleAndPresetActionsOptions {
  rules: Rule[];
  enabled: string[];
  enabledSet: Set<string>;
  input: string;
  activeReplacements: ReplacementPair[];
  effectiveConversion: CharacterConversion;
  conversionAvailable: boolean;
  activeUserPresets: UserPreset[];
  setEnabled: (enabled: string[]) => void;
  setReplacements?: (replacements: ReplacementPair[]) => void;
  setConversion?: (conversion: CharacterConversion) => void;
  setUserPresets?: (presets: UserPreset[]) => void;
  scheduleIfRealtime: (
    nextInput: string,
    nextEnabled: string[],
    options: { replacements?: ReplacementPair[]; conversion?: CharacterConversion },
  ) => void;
  persistSettings: (patch?: Partial<UserSettings>) => void;
}

export interface UseRuleAndPresetActionsResult {
  onToggleRule: (key: string) => void;
  onSetAll: (on: boolean) => void;
  onResetDefaults: () => void;
  onReplacementsChange: (replacements: ReplacementPair[]) => void;
  onConversionChange: (conversion: CharacterConversion) => void;
  onApplyPreset: (preset: Preset) => void;
  onSaveUserPreset: (name: string) => void;
  onDeleteUserPreset: (name: string) => void;
  onImportUserPresets: (mergedPresets: UserPreset[]) => void;
}

/** 规则开关、自定义替换、简繁转换及内置/自定义预设相关设置动作。 */
export function useRuleAndPresetActions({
  rules,
  enabled,
  enabledSet,
  input,
  activeReplacements,
  effectiveConversion,
  conversionAvailable,
  activeUserPresets,
  setEnabled,
  setReplacements,
  setConversion,
  setUserPresets,
  scheduleIfRealtime,
  persistSettings,
}: UseRuleAndPresetActionsOptions): UseRuleAndPresetActionsResult {
  const onToggleRule = useCallback(
    (key: string) => {
      const next = enabledSet.has(key)
        ? enabled.filter((current) => current !== key)
        : [...enabled, key];
      setEnabled(next);
      scheduleIfRealtime(input, next, {
        replacements: activeReplacements,
        conversion: effectiveConversion,
      });
      persistSettings({
        enabled: next,
        last_input: input,
        replacements: activeReplacements,
        conversion: effectiveConversion,
      });
    },
    [
      activeReplacements,
      effectiveConversion,
      enabled,
      enabledSet,
      input,
      persistSettings,
      scheduleIfRealtime,
      setEnabled,
    ],
  );

  const onSetAll = useCallback(
    (on: boolean) => {
      const next = on ? rules.map((rule) => rule.key) : [];
      setEnabled(next);
      scheduleIfRealtime(input, next, {
        replacements: activeReplacements,
        conversion: effectiveConversion,
      });
      persistSettings({
        enabled: next,
        last_input: input,
        replacements: activeReplacements,
        conversion: effectiveConversion,
      });
    },
    [
      activeReplacements,
      effectiveConversion,
      input,
      persistSettings,
      rules,
      scheduleIfRealtime,
      setEnabled,
    ],
  );

  const onResetDefaults = useCallback(() => {
    const next = rules.filter((rule) => rule.default).map((rule) => rule.key);
    setEnabled(next);
    scheduleIfRealtime(input, next, {
      replacements: activeReplacements,
      conversion: effectiveConversion,
    });
    persistSettings({
      enabled: next,
      last_input: input,
      replacements: activeReplacements,
      conversion: effectiveConversion,
    });
  }, [
    activeReplacements,
    effectiveConversion,
    input,
    persistSettings,
    rules,
    scheduleIfRealtime,
    setEnabled,
  ]);

  const onReplacementsChange = useCallback(
    (nextReplacements: ReplacementPair[]) => {
      setReplacements?.(nextReplacements);
      scheduleIfRealtime(input, enabled, {
        replacements: nextReplacements,
        conversion: effectiveConversion,
      });
      persistSettings({
        replacements: nextReplacements,
        conversion: effectiveConversion,
        last_input: input,
      });
    },
    [effectiveConversion, enabled, input, persistSettings, scheduleIfRealtime, setReplacements],
  );

  const onConversionChange = useCallback(
    (nextConversion: CharacterConversion) => {
      const effectiveNextConversion = conversionAvailable ? nextConversion : "none";
      setConversion?.(effectiveNextConversion);
      scheduleIfRealtime(input, enabled, {
        replacements: activeReplacements,
        conversion: effectiveNextConversion,
      });
      persistSettings({
        conversion: effectiveNextConversion,
        replacements: activeReplacements,
        last_input: input,
      });
    },
    [
      activeReplacements,
      conversionAvailable,
      enabled,
      input,
      persistSettings,
      scheduleIfRealtime,
      setConversion,
    ],
  );

  const onApplyPreset = useCallback(
    (preset: Preset) => {
      const nextEnabled =
        preset.selection.mode === "all"
          ? rules.map((rule) => rule.key)
          : preset.selection.mode === "defaults"
            ? rules.filter((rule) => rule.default).map((rule) => rule.key)
            : preset.selection.mode === "only"
              ? preset.selection.keys.filter((key) => rules.some((rule) => rule.key === key))
              : [];
      const nextConversion = conversionAvailable ? preset.conversion : "none";
      setEnabled(nextEnabled);
      setReplacements?.(preset.replacements);
      setConversion?.(nextConversion);
      scheduleIfRealtime(input, nextEnabled, {
        replacements: preset.replacements,
        conversion: nextConversion,
      });
      persistSettings({
        enabled: nextEnabled,
        last_input: input,
        replacements: preset.replacements,
        conversion: nextConversion,
      });
    },
    [
      conversionAvailable,
      input,
      persistSettings,
      rules,
      scheduleIfRealtime,
      setConversion,
      setEnabled,
      setReplacements,
    ],
  );

  const onSaveUserPreset = useCallback(
    (name: string) => {
      const next: UserPreset[] = [
        ...activeUserPresets,
        {
          name,
          enabled: [...enabled],
          replacements: activeReplacements.map((item) => ({ ...item })),
          conversion: effectiveConversion,
        },
      ];
      setUserPresets?.(next);
      persistSettings({ user_presets: next });
    },
    [
      activeReplacements,
      activeUserPresets,
      effectiveConversion,
      enabled,
      persistSettings,
      setUserPresets,
    ],
  );

  const onDeleteUserPreset = useCallback(
    (name: string) => {
      const next = activeUserPresets.filter((preset) => preset.name !== name);
      setUserPresets?.(next);
      persistSettings({ user_presets: next });
    },
    [activeUserPresets, persistSettings, setUserPresets],
  );

  const onImportUserPresets = useCallback(
    (mergedPresets: UserPreset[]) => {
      setUserPresets?.(mergedPresets);
      persistSettings({ user_presets: mergedPresets });
    },
    [persistSettings, setUserPresets],
  );

  return {
    onToggleRule,
    onSetAll,
    onResetDefaults,
    onReplacementsChange,
    onConversionChange,
    onApplyPreset,
    onSaveUserPreset,
    onDeleteUserPreset,
    onImportUserPresets,
  };
}
