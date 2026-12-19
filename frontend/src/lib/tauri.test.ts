import { describe, expect, it } from "vitest";

import { formatTextDetailed, normalizeCommandError } from "./tauri";

describe("normalizeCommandError", () => {
  it("保留受支持的错误 code，但使用固定安全消息", () => {
    const result = normalizeCommandError({
      code: "settings_path_unsafe",
      message: "原始路径 /home/user/private/rules.yaml",
    });

    expect(result).toEqual({
      code: "settings_path_unsafe",
      message: "设置路径不安全，已拒绝写入。",
    });
    expect(result.message).not.toContain("/home/user");
  });

  it("未知 code、Error 和字符串异常均回退为内部安全错误", () => {
    expect(normalizeCommandError({ code: "unknown", message: "secret" })).toEqual({
      code: "internal",
      message: "操作失败，请检查输入后重试。",
    });
    expect(normalizeCommandError(new Error("disk path /private/secret"))).toEqual({
      code: "internal",
      message: "操作失败，请检查输入后重试。",
    });
    expect(normalizeCommandError("token=secret")).toEqual({
      code: "internal",
      message: "操作失败，请检查输入后重试。",
    });
  });
});

describe("formatTextDetailed (demo mode)", () => {
  it("非 Tauri 环境返回回退文本并标记 diffSkipped=demo，不在 JS 复制命中统计", async () => {
    const outcome = await formatTextDetailed(
      { text: "在GitHub上", selection: { mode: "defaults" } },
      { includeDiff: true },
    );

    expect(outcome).toEqual({
      text: "在 GitHub 上",
      ruleHits: [],
      requestHits: { replacements: 0, conversion: 0 },
      totalChanges: 0,
      diff: null,
      diffSkipped: "demo",
    });
  });

  it("规则选择为 none 时原样返回原文", async () => {
    const outcome = await formatTextDetailed({ text: "在GitHub上", selection: { mode: "none" } });
    expect(outcome.text).toBe("在GitHub上");
    expect(outcome.diffSkipped).toBe("demo");
  });
});