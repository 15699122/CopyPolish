import { Fragment } from "react";

import type { DiffSegment } from "@/lib/tauri";

const SPECIAL_CODEPOINT_NAMES = new Set([
  0x00a0, // NBSP
  0x00ad, // SOFT HYPHEN
  0x2007, // FIGURE SPACE
  0x200b, // ZWSP
  0x200c, // ZWNJ
  0x200d, // ZWJ
  0x202f, // NNBSP
  0x2060, // WORD JOINER
  0xfeff, // BOM / ZWNBSP
]);

/** 将被删除内容中的不可见/特殊空白字符转为可见的 U+XXXX 标注，供 tooltip 展示。 */
export function formatDeletedTooltip(text: string): string {
  return Array.from(text)
    .map((ch) => {
      const code = ch.codePointAt(0);
      if (code !== undefined && SPECIAL_CODEPOINT_NAMES.has(code)) {
        return `U+${code.toString(16).toUpperCase().padStart(4, "0")}`;
      }
      if (ch === " ") return "␣";
      if (ch === "\n") return "↵";
      return ch;
    })
    .join("");
}

export interface OutputDiffViewProps {
  output: string;
  diff: DiffSegment[] | null;
  highlightEnabled: boolean;
}

const WHITESPACE_ONLY_RE = /^[\s\u00A0\u2007\u202F]+$/u;

/**
 * 排版结果展示组件：
 * - 关闭高亮或无 diff 时直接渲染纯文本；
 * - 开启高亮时：Insert 以高对比度 `<mark>` 突出（纯空格改动附加纯 CSS 指示点，不写入文本节点）；
 *   Delete 仅以细竖线 `<del>` 标记（tooltip 展示被删字符），不把被删文本塞回正文，
 *   避免阅读干扰；拖选与复制按钮仍读取 100% 纯文本 `output`。
 */
export function OutputDiffView({ output, diff, highlightEnabled }: OutputDiffViewProps) {
  if (!highlightEnabled || !diff) {
    return (
      <pre
        className="editor-text w-full whitespace-pre-wrap wrap-break-word"
        data-testid="output-text"
      >
        {output}
      </pre>
    );
  }

  let offset = 0;

  return (
    <pre
      className="editor-text w-full whitespace-pre-wrap wrap-break-word"
      data-testid="output-text"
      data-diff-highlighted="true"
    >
      {diff.map((segment) => {
        const segmentKey = `${segment.op}-${offset}`;
        offset += segment.text.length;
        if (segment.op === "equal") {
          return <Fragment key={segmentKey}>{segment.text}</Fragment>;
        }
        if (segment.op === "insert") {
          const whitespaceOnly = WHITESPACE_ONLY_RE.test(segment.text);
          return (
            <mark
              key={segmentKey}
              data-diff-op="insert"
              data-diff-whitespace={whitespaceOnly ? "true" : undefined}
              className={whitespaceOnly ? "diff-insert diff-insert-space" : "diff-insert"}
            >
              {segment.text}
            </mark>
          );
        }
        const label = `已删除：${formatDeletedTooltip(segment.text)}`;
        return (
          <del
            key={segmentKey}
            data-diff-op="delete"
            title={label}
            className="diff-delete"
          />
        );
      })}
    </pre>
  );
}
