import { useMemo } from "react";

import type { DiffSkipReason, RequestHits, Rule, RuleHit } from "@/lib/tauri";

export interface RuleHitSummaryProps {
  rules: Rule[];
  ruleHits: RuleHit[];
  requestHits: RequestHits;
  totalChanges: number;
  diffSkipped: DiffSkipReason | null;
  isDemoMode: boolean;
  hasOutput: boolean;
}

/**
 * 结果统计栏右侧的命中摘要与可展开规则明细。
 * 规则展示名完全来自后端下发的 `rules` 元数据，前端不维护规则副本。
 */
export function RuleHitSummary({
  rules,
  ruleHits,
  requestHits,
  totalChanges,
  diffSkipped,
  isDemoMode,
  hasOutput,
}: RuleHitSummaryProps) {
  const ruleNameByKey = useMemo(() => {
    const map = new Map<string, string>();
    for (const rule of rules) {
      map.set(rule.key, rule.name);
    }
    return map;
  }, [rules]);

  if (!hasOutput) return null;

  if (isDemoMode || diffSkipped === "demo") {
    return (
      <span className="ml-2 text-muted-foreground" data-testid="rule-hit-summary">
        · 演示模式不提供命中统计与差异高亮
      </span>
    );
  }

  const skipNote =
    diffSkipped === "tooLarge" || diffSkipped === "timeout"
      ? "（文本较长，未生成高亮）"
      : "";

  if (totalChanges === 0) {
    return (
      <span className="ml-2 text-muted-foreground" data-testid="rule-hit-summary">
        · 无改动{skipNote}
      </span>
    );
  }

  const hasDetailItems =
    ruleHits.length > 0 || requestHits.replacements > 0 || requestHits.conversion > 0;

  if (!hasDetailItems) {
    return (
      <span className="ml-2 text-muted-foreground" data-testid="rule-hit-summary">
        · 改动 {totalChanges} 处{skipNote}
      </span>
    );
  }

  return (
    <details className="ml-2 inline-block align-top" data-testid="rule-hit-details">
      <summary
        className="cursor-pointer select-none text-muted-foreground hover:text-foreground"
        data-testid="rule-hit-summary"
      >
        · 改动 {totalChanges} 处{skipNote}
      </summary>
      <ul
        className="mt-1.5 space-y-1 rounded-md border border-border bg-muted/40 px-3 py-2 text-xs text-foreground"
        data-testid="rule-hit-list"
      >
        {ruleHits.map((hit) => (
          <li key={hit.key} className="flex items-center justify-between gap-4">
            <span>{ruleNameByKey.get(hit.key) ?? hit.key}</span>
            <span className="tabular-nums text-muted-foreground">{hit.count} 处</span>
          </li>
        ))}
        {requestHits.replacements > 0 && (
          <li className="flex items-center justify-between gap-4">
            <span>自定义替换</span>
            <span className="tabular-nums text-muted-foreground">
              {requestHits.replacements} 处
            </span>
          </li>
        )}
        {requestHits.conversion > 0 && (
          <li className="flex items-center justify-between gap-4">
            <span>简繁转换</span>
            <span className="tabular-nums text-muted-foreground">
              {requestHits.conversion} 处
            </span>
          </li>
        )}
      </ul>
    </details>
  );
}
