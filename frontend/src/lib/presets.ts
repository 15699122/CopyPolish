import type { CharacterConversion, Preset, ReplacementPair, Rule, UserPreset } from "@/lib/tauri";

export const CUSTOM_PRESET_VALUE = "__custom__";

export function builtinPresetOptionValue(key: string): string {
  return `builtin:${key}`;
}

export function userPresetOptionValue(name: string): string {
  return `user:${name}`;
}

export function userPresetToPreset(preset: UserPreset): Preset {
  return {
    key: `user:${preset.name}`,
    name: preset.name,
    description: `自定义预设（${preset.enabled.length} 条规则）`,
    selection: { mode: "only", keys: preset.enabled },
    replacements: preset.replacements,
    conversion: preset.conversion,
  };
}

export function resolvePresetEnabledKeys(preset: Preset, rules: Rule[]): string[] {
  if (preset.selection.mode === "all") return rules.map((rule) => rule.key);
  if (preset.selection.mode === "defaults") {
    return rules.filter((rule) => rule.default).map((rule) => rule.key);
  }
  if (preset.selection.mode === "only") {
    const valid = new Set(rules.map((rule) => rule.key));
    return preset.selection.keys.filter((key) => valid.has(key));
  }
  return [];
}

function areKeySetsEqual(a: string[], b: string[]): boolean {
  const setA = new Set(a);
  const setB = new Set(b);
  if (setA.size !== setB.size) return false;
  for (const key of setA) {
    if (!setB.has(key)) return false;
  }
  return true;
}

function areReplacementsEqual(a: ReplacementPair[], b: ReplacementPair[]): boolean {
  if (a.length !== b.length) return false;
  return a.every(
    (item, idx) =>
      item.from === b[idx].from &&
      item.to === b[idx].to &&
      item.active === b[idx].active &&
      Boolean(item.is_regex) === Boolean(b[idx].is_regex),
  );
}

/**
 * 计算当前规则/替换/转换组合对应的快捷预设选项值；
 * 若未精确匹配任何内置或自定义预设，返回 `CUSTOM_PRESET_VALUE`（自定义态）。
 */
export function findActivePresetValue(params: {
  enabled: string[];
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
  rules: Rule[];
  presets: Preset[];
  userPresets: UserPreset[];
  conversionAvailable: boolean;
}): string {
  const { enabled, replacements, conversion, rules, presets, userPresets, conversionAvailable } =
    params;
  const effectiveCurrent = conversionAvailable ? conversion : "none";
  const validRuleKeys = new Set(rules.map((rule) => rule.key));
  const normalizedEnabled =
    validRuleKeys.size > 0 ? enabled.filter((key) => validRuleKeys.has(key)) : enabled;

  for (const preset of presets) {
    const presetKeys = resolvePresetEnabledKeys(preset, rules);
    const effectivePresetConv = conversionAvailable ? preset.conversion : "none";
    if (
      areKeySetsEqual(normalizedEnabled, presetKeys) &&
      areReplacementsEqual(replacements, preset.replacements) &&
      effectiveCurrent === effectivePresetConv
    ) {
      return builtinPresetOptionValue(preset.key);
    }
  }

  for (const userPreset of userPresets) {
    const presetKeys =
      validRuleKeys.size > 0
        ? userPreset.enabled.filter((key) => validRuleKeys.has(key))
        : userPreset.enabled;
    const effectivePresetConv = conversionAvailable ? userPreset.conversion : "none";
    if (
      areKeySetsEqual(normalizedEnabled, presetKeys) &&
      areReplacementsEqual(replacements, userPreset.replacements) &&
      effectiveCurrent === effectivePresetConv
    ) {
      return userPresetOptionValue(userPreset.name);
    }
  }

  return CUSTOM_PRESET_VALUE;
}
