import { invoke } from "@tauri-apps/api/core";

import { isTauri } from "./core";
import {
  normalizeCommandError,
  type BuildCapabilities,
  type CommandError,
  type FormatDetailedOptions,
  type FormatOutcome,
  type FormatRequest,
  type Preset,
  type ReplacementIssue,
  type ReplacementPair,
  type Rule,
} from "./types";

// 浏览器回退：不维护规则副本。桌面端的规则列表与排版完全由 Rust 注册表
// 驱动；浏览器预览只提供最小化的空格/标点演示效果，用于 UI 开发，
// 不代表桌面端完整引擎行为。
function fallbackFormat(text: string): string {
  const cjk = "[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]";
  return text
    .replace(new RegExp(`(?<=${cjk})(?=[A-Za-z])`, "g"), " ")
    .replace(new RegExp(`(?<=[A-Za-z])(?=${cjk})`, "g"), " ")
    .replace(new RegExp(`(?<=${cjk})(?=\\d)`, "g"), " ")
    .replace(new RegExp(`(?<=\\d)(?=${cjk})`, "g"), " ")
    // 上标结尾的科学单位片段（如 mg·mL⁻¹）与中文之间的边界，对齐桌面端
    // spacing.cjk-latin 的 break_superscript_unit_boundaries 行为。
    .replace(new RegExp(`(?<=[\\u00b9\\u00b2\\u00b3\\u2070-\\u209f])(?=${cjk})`, "g"), " ")
    .replace(/\s+([，。；：！？、）】》」』])/g, "$1")
    .replace(/([，。；：！？、））】》」』])\s+/g, "$1");
}

export async function formatText(request: FormatRequest): Promise<string> {
  if (!isTauri()) {
    if (request.selection.mode === "none") return request.text;
    return fallbackFormat(request.text);
  }
  const payload = {
    text: request.text,
    selection: request.selection,
    replacements: request.replacements ?? null,
    conversion: request.conversion ?? null,
  };
  const e2e = import.meta.env.VITE_COPYPOLISH_E2E === "true";
  if (e2e) {
    window.__COPYPOLISH_E2E__ = {
      ...window.__COPYPOLISH_E2E__,
      lastFormatRequest: payload,
      lastFormatResult: undefined,
      lastFormatError: undefined,
    };
  }
  try {
    const result = await invoke<string>("format_text", payload);
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatResult: result,
        lastFormatError: undefined,
      };
    }
    return result;
  } catch (cause) {
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatError: normalizeCommandError(cause),
      };
    }
    throw normalizeCommandError(cause);
  }
}

export async function formatTextDetailed(
  request: FormatRequest,
  options: FormatDetailedOptions = {},
): Promise<FormatOutcome> {
  if (!isTauri()) {
    const text = request.selection.mode === "none" ? request.text : fallbackFormat(request.text);
    return {
      text,
      ruleHits: [],
      requestHits: { replacements: 0, conversion: 0 },
      totalChanges: 0,
      diff: null,
      diffSkipped: "demo",
    };
  }
  const payload = {
    text: request.text,
    selection: request.selection,
    replacements: request.replacements ?? null,
    conversion: request.conversion ?? null,
    includeDiff: options.includeDiff ?? false,
  };
  const e2e = import.meta.env.VITE_COPYPOLISH_E2E === "true";
  if (e2e) {
    window.__COPYPOLISH_E2E__ = {
      ...window.__COPYPOLISH_E2E__,
      lastFormatRequest: payload,
      lastFormatResult: undefined,
      lastFormatOutcome: undefined,
      lastFormatError: undefined,
    };
  }
  try {
    const outcome = await invoke<FormatOutcome>("format_text_detailed", payload);
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatResult: outcome.text,
        lastFormatOutcome: outcome,
        lastFormatError: undefined,
      };
    }
    return outcome;
  } catch (cause) {
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatError: normalizeCommandError(cause),
      };
    }
    throw normalizeCommandError(cause);
  }
}

/** 浏览器预览为演示模式：规则列表由桌面端注册表提供，此处返回空列表。 */
export async function getRules(): Promise<Rule[]> {
  if (!isTauri()) return [];
  return invoke<Rule[]>("get_rules");
}

export async function getEnabledDefaults(): Promise<string[]> {
  if (!isTauri()) return [];
  return invoke<string[]>("get_enabled_defaults");
}

/** 返回 Rust 内置工作流预设；浏览器预览不伪造预设内容。 */
export async function getPresets(): Promise<Preset[]> {
  if (!isTauri()) return [];
  return invoke<Preset[]>("get_presets");
}

/** 返回当前构建是否包含可选的简繁转换实现。浏览器预览不宣称该能力。 */
export async function getBuildCapabilities(): Promise<BuildCapabilities> {
  if (!isTauri()) return { simplifiedTradConversion: false };
  return invoke<BuildCapabilities>("get_build_capabilities");
}

/** 逐条校验自定义替换项（供 GUI 行内错误提示）；浏览器演示模式不伪造 Rust 校验。 */
export async function validateReplacements(
  replacements: ReplacementPair[],
): Promise<ReplacementIssue[]> {
  if (!isTauri()) return [];
  return invoke<ReplacementIssue[]>("validate_replacements", { replacements });
}

/** 校验自定义预设名称；浏览器演示模式直接拒绝。 */
export async function validateUserPresetName(
  name: string,
  existingNames: string[],
): Promise<string> {
  if (!isTauri()) {
    throw {
      code: "invalid_preset_name",
      message: "演示模式不提供自定义预设（需桌面版 Rust 校验）。",
    } satisfies CommandError;
  }
  try {
    return await invoke<string>("validate_user_preset_name", { name, existingNames });
  } catch (cause) {
    if (
      typeof cause === "object" &&
      cause !== null &&
      "message" in cause &&
      typeof (cause as CommandError).message === "string"
    ) {
      throw {
        code: "invalid_preset_name",
        message: (cause as CommandError).message,
      } satisfies CommandError;
    }
    throw normalizeCommandError(cause);
  }
}
