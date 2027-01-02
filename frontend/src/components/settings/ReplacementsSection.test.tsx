import { useState } from "react";

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { CharacterConversion } from "@/lib/tauri";

import { ReplacementsSection } from "./ReplacementsSection";

function ControlledSection({
  initialReplacements,
  initialConversion = "none",
  onReplacementsChange,
  onConversionChange,
  buildCapabilities = { simplifiedTradConversion: true },
}: {
  initialReplacements: { from: string; to: string; active: boolean }[];
  initialConversion?: CharacterConversion;
  onReplacementsChange?: (next: { from: string; to: string; active: boolean }[]) => void;
  onConversionChange?: (next: CharacterConversion) => void;
  buildCapabilities?: { simplifiedTradConversion: boolean };
}) {
  const [replacements, setReplacements] = useState(initialReplacements);
  const [conversion, setConversion] = useState(initialConversion);

  return (
    <ReplacementsSection
      replacements={replacements}
      conversion={conversion}
      buildCapabilities={buildCapabilities}
      onReplacementsChange={(next) => {
        setReplacements(next);
        onReplacementsChange?.(next);
      }}
      onConversionChange={(next) => {
        setConversion(next);
        onConversionChange?.(next);
      }}
    />
  );
}

describe("ReplacementsSection", () => {

  it("添加、编辑、停用和删除替换项", async () => {
    const user = userEvent.setup();
    const onReplacementsChange = vi.fn();

    render(<ControlledSection initialReplacements={[]} onReplacementsChange={onReplacementsChange} />);

    await user.click(screen.getByTestId("replacement-add"));
    expect(onReplacementsChange).toHaveBeenLastCalledWith([
      { from: "", to: "", active: true },
    ]);

    await user.type(screen.getByTestId("replacement-from-0"), "TODO");
    expect(onReplacementsChange).toHaveBeenLastCalledWith([
      { from: "TODO", to: "", active: true },
    ]);

    await user.type(screen.getByTestId("replacement-to-0"), "待办");
    expect(onReplacementsChange).toHaveBeenLastCalledWith([
      { from: "TODO", to: "待办", active: true },
    ]);

    await user.click(screen.getByTestId("replacement-active-0"));
    expect(onReplacementsChange).toHaveBeenLastCalledWith([
      { from: "TODO", to: "待办", active: false },
    ]);

    await user.click(screen.getByTestId("replacement-remove-0"));
    expect(onReplacementsChange).toHaveBeenLastCalledWith([]);
  });

  it("按列表顺序显示替换项并切换简繁转换", async () => {
    const user = userEvent.setup();
    const onConversionChange = vi.fn();
    const replacements = [
      { from: "A", to: "甲", active: true },
      { from: "B", to: "乙", active: false },
    ];

    render(
      <ControlledSection
        initialReplacements={replacements}
        onConversionChange={onConversionChange}
      />,
    );

    expect(screen.getByTestId("replacement-from-0")).toHaveValue("A");
    expect(screen.getByTestId("replacement-from-1")).toHaveValue("B");
    expect(
      screen.getByTestId("replacement-from-0").compareDocumentPosition(screen.getByTestId("replacement-from-1")) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(screen.getByTestId("replacement-active-1")).not.toBeChecked();

    await user.selectOptions(screen.getByTestId("conversion-select"), "s2t");
    expect(onConversionChange).toHaveBeenCalledWith("s2t");
    expect(screen.getByTestId("conversion-select")).toHaveValue("s2t");

    await user.selectOptions(screen.getByTestId("conversion-select"), "s2tw");
    expect(onConversionChange).toHaveBeenCalledWith("s2tw");
    expect(screen.getByTestId("conversion-select")).toHaveValue("s2tw");

    await user.selectOptions(screen.getByTestId("conversion-select"), "tw2s");
    expect(onConversionChange).toHaveBeenCalledWith("tw2s");
    expect(screen.getByTestId("conversion-select")).toHaveValue("tw2s");

    await user.selectOptions(screen.getByTestId("conversion-select"), "s2twp");
    expect(onConversionChange).toHaveBeenCalledWith("s2twp");
    expect(screen.getByTestId("conversion-select")).toHaveValue("s2twp");

    await user.selectOptions(screen.getByTestId("conversion-select"), "tw2sp");
    expect(onConversionChange).toHaveBeenCalledWith("tw2sp");
    expect(screen.getByTestId("conversion-select")).toHaveValue("tw2sp");

    await user.selectOptions(screen.getByTestId("conversion-select"), "s2hk");
    expect(onConversionChange).toHaveBeenCalledWith("s2hk");
    expect(screen.getByTestId("conversion-select")).toHaveValue("s2hk");

    await user.selectOptions(screen.getByTestId("conversion-select"), "hk2s");
    expect(onConversionChange).toHaveBeenCalledWith("hk2s");
    expect(screen.getByTestId("conversion-select")).toHaveValue("hk2s");
  });

  it("默认构建禁用简繁转换并显示能力提示", () => {
    render(
      <ControlledSection
        initialReplacements={[]}
        buildCapabilities={{ simplifiedTradConversion: false }}
      />,
    );

    expect(screen.getByTestId("conversion-select")).toHaveValue("none");
    expect(screen.getByRole("option", { name: "繁体转简体" })).toBeDisabled();
    expect(screen.getByRole("option", { name: "简体转繁体" })).toBeDisabled();
    expect(screen.getByRole("option", { name: "简体转台湾正体（仅字形）" })).toBeDisabled();
    expect(screen.getByRole("option", { name: "台湾正体转简体（仅字形）" })).toBeDisabled();
    expect(screen.getByRole("option", { name: "简体转台湾正体（含地区词）" })).toBeDisabled();
    expect(screen.getByRole("option", { name: "台湾正体转简体（含地区词）" })).toBeDisabled();
    expect(screen.getByRole("option", { name: "简体转香港繁体" })).toBeDisabled();
    expect(screen.getByRole("option", { name: "香港繁体转简体" })).toBeDisabled();
    expect(screen.getByText(/当前构建未包含简繁转换能力/)).toBeInTheDocument();
  });
});