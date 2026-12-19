import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { formatDeletedTooltip, OutputDiffView } from "./OutputDiffView";

describe("OutputDiffView", () => {
  it("关闭高亮时渲染纯文本，不包含 mark 或 del 节点", () => {
    const { container } = render(
      <OutputDiffView
        output="在 GitHub 上"
        diff={[
          { op: "equal", text: "在" },
          { op: "insert", text: " " },
          { op: "equal", text: "GitHub" },
          { op: "insert", text: " " },
          { op: "equal", text: "上" },
        ]}
        highlightEnabled={false}
      />,
    );

    expect(screen.getByTestId("output-text").textContent).toBe("在 GitHub 上");
    expect(container.querySelectorAll("mark")).toHaveLength(0);
    expect(container.querySelectorAll("del")).toHaveLength(0);
  });

  it("开启高亮时渲染 insert mark 与 delete 细竖线标记且不把被删文本塞回正文", () => {
    const { container } = render(
      <OutputDiffView
        output="在 GitHub 上"
        diff={[
          { op: "equal", text: "在" },
          { op: "delete", text: "\u200B" },
          { op: "insert", text: " " },
          { op: "equal", text: "GitHub" },
          { op: "insert", text: " " },
          { op: "equal", text: "上" },
        ]}
        highlightEnabled={true}
      />,
    );

    const pre = screen.getByTestId("output-text");
    expect(pre.textContent).toBe("在 GitHub 上");
    const marks = container.querySelectorAll("mark");
    expect(marks).toHaveLength(2);
    expect(marks[0].getAttribute("data-diff-whitespace")).toBe("true");
    expect(marks[0].className).toContain("diff-insert-space");
    const del = container.querySelector("del");
    expect(del).not.toBeNull();
    expect(del?.textContent).toBe("");
    expect(del?.getAttribute("title")).toBe("已删除：U+200B");
  });

  it("纯空格插入与文本插入区分样式标记，且 textContent 保持 100% 纯文本", () => {
    const { container } = render(
      <OutputDiffView
        output="在 LeanCloud 上，花了 5000 元"
        diff={[
          { op: "equal", text: "在" },
          { op: "insert", text: " " },
          { op: "equal", text: "LeanCloud" },
          { op: "insert", text: " " },
          { op: "equal", text: "上，花了" },
          { op: "insert", text: " " },
          { op: "equal", text: "5000" },
          { op: "insert", text: " " },
          { op: "equal", text: "元" },
        ]}
        highlightEnabled={true}
      />,
    );

    const pre = screen.getByTestId("output-text");
    expect(pre.getAttribute("data-diff-highlighted")).toBe("true");
    expect(pre.textContent).toBe("在 LeanCloud 上，花了 5000 元");
    const marks = container.querySelectorAll('mark[data-diff-op="insert"][data-diff-whitespace="true"]');
    expect(marks).toHaveLength(4);
    for (const mark of marks) {
      expect(mark.textContent).toBe(" ");
    }
  });

  it("formatDeletedTooltip 将常见不可见与不可断字符转为 U+XXXX 形式", () => {
    expect(formatDeletedTooltip("\u200B\uFEFF\u00A0")).toBe("U+200BU+FEFFU+00A0");
    expect(formatDeletedTooltip(" \n")).toBe("␣↵");
  });
});
