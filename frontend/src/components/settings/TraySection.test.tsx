import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TraySection } from "./TraySection";
import { DEFAULT_TRAY_SETTINGS, type DesktopRuntimeStatus } from "@/lib/tauri";

const runtimeOk: DesktopRuntimeStatus = {
  trayActive: true,
  trayError: null,
  hotkeyStatus: "disabled",
  hotkeyBinding: null,
  hotkeyError: null,
};

describe("TraySection", () => {
  it("disables toggles and shows demo notice in browser preview", () => {
    render(
      <TraySection
        tray={DEFAULT_TRAY_SETTINGS}
        runtimeStatus={runtimeOk}
        isDemoMode={true}
        onChange={vi.fn()}
      />,
    );
    expect(screen.getByTestId("tray-demo-notice")).toBeInTheDocument();
    expect(screen.getByTestId("tray-enabled-toggle")).toBeDisabled();
    expect(screen.getByTestId("tray-close-toggle")).toBeDisabled();
  });

  it("gates close_to_tray on tray.enabled and clears it when tray is disabled", () => {
    const onChange = vi.fn();
    const { rerender } = render(
      <TraySection
        tray={DEFAULT_TRAY_SETTINGS}
        runtimeStatus={runtimeOk}
        isDemoMode={false}
        onChange={onChange}
      />,
    );

    expect(screen.getByTestId("tray-close-toggle")).toBeDisabled();
    fireEvent.click(screen.getByTestId("tray-enabled-toggle"));
    expect(onChange).toHaveBeenCalledWith({ enabled: true, close_to_tray: false });

    rerender(
      <TraySection
        tray={{ enabled: true, close_to_tray: true }}
        runtimeStatus={{ ...runtimeOk, trayActive: false, trayError: "系统托盘初始化失败" }}
        isDemoMode={false}
        onChange={onChange}
      />,
    );
    expect(screen.getByTestId("tray-close-toggle")).not.toBeDisabled();
    expect(screen.getByTestId("tray-status-error")).toHaveTextContent("系统托盘初始化失败");

    fireEvent.click(screen.getByTestId("tray-enabled-toggle"));
    expect(onChange).toHaveBeenCalledWith({ enabled: false, close_to_tray: false });
  });
});
