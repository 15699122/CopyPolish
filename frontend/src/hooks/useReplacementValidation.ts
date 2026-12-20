import { useEffect, useRef, useState } from "react";

import { validateReplacements, type ReplacementIssue, type ReplacementPair } from "@/lib/tauri";

/** 防抖调用后端 `validate_replacements`，返回按行索引映射的内联错误。 */
export function useReplacementValidation(
  replacements: ReplacementPair[],
  delayMs = 150,
): Map<number, ReplacementIssue> {
  const [issues, setIssues] = useState<Map<number, ReplacementIssue>>(() => new Map());
  const requestIdRef = useRef(0);

  useEffect(() => {
    const hasRegex = replacements.some((item) => item.is_regex === true);
    if (!hasRegex) {
      requestIdRef.current += 1;
      setIssues((prev) => (prev.size === 0 ? prev : new Map()));
      return;
    }

    const requestId = ++requestIdRef.current;
    const timer = window.setTimeout(() => {
      validateReplacements(replacements)
        .then((result) => {
          if (requestIdRef.current !== requestId) return;
          const next = new Map<number, ReplacementIssue>();
          for (const issue of result) {
            next.set(issue.index, issue);
          }
          setIssues(next);
        })
        .catch(() => {
          if (requestIdRef.current !== requestId) return;
          setIssues(new Map());
        });
    }, delayMs);

    return () => {
      window.clearTimeout(timer);
    };
  }, [replacements, delayMs]);

  return issues;
}
