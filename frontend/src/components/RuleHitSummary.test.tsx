import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { Rule } from "@/lib/tauri";
import { RuleHitSummary } from "./RuleHitSummary";

const sampleRules: Rule[] = [
  {
    key: "cleanup.invisible-chars",
    section: "文本清洗",
    name: "清理不可见字符",
    example: { before: "a\u200Bb", after: "ab" },
    disputed: false,
    default: false,
  },
  {
    key: "spacing.cjk-latin",
    section: "空格",
    name: "中英文之间需要增加空格",
    example: { before: "在GitHub上", after: "在 GitHub 上" },
    disputed: false,
    default: true,
  },
];

describe("RuleHitSummary", () => {
  it("按已加载规则元数据展示中文名称、计数与请求层命中", () => {
    render(
      <RuleHitSummary
        rules={sampleRules}
        ruleHits={[
          { key: "cleanup.invisible-chars", count: 1 },
          { key: "spacing.cjk-latin", count: 2 },
        ]}
        requestHits={{ replacements: 1, conversion: 0 }}
        totalChanges={4}
        diffSkipped={null}
        isDemoMode={false}
        hasOutput={true}
      />,
    );

    expect(screen.getByTestId("rule-hit-summary").textContent).toContain("改动 4 处");
    const list = screen.getByTestId("rule-hit-list").textContent ?? "";
    expect(list).toContain("清理不可见字符");
    expect(list).toContain("中英文之间需要增加空格");
    expect(list).toContain("自定义替换");
  });

  it("长文本跳过 diff 时显示未生成高亮提示", () => {
    render(
      <RuleHitSummary
        rules={sampleRules}
        ruleHits={[{ key: "spacing.cjk-latin", count: 2 }]}
        requestHits={{ replacements: 0, conversion: 0 }}
        totalChanges={2}
        diffSkipped="tooLarge"
        isDemoMode={false}
        hasOutput={true}
      />,
    );

    expect(screen.getByTestId("rule-hit-summary").textContent).toContain("文本较长，未生成高亮");
  });

  it("演示模式显示边界说明", () => {
    render(
      <RuleHitSummary
        rules={[]}
        ruleHits={[]}
        requestHits={{ replacements: 0, conversion: 0 }}
        totalChanges={0}
        diffSkipped="demo"
        isDemoMode={true}
        hasOutput={true}
      />,
    );

    expect(screen.getByTestId("rule-hit-summary").textContent).toContain(
      "演示模式不提供命中统计与差异高亮",
    );
  });
});
