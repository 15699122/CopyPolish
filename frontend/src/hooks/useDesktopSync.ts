import { useEffect, useRef, useState } from "react";

import {
  getDesktopRuntimeStatus,
  onSettingsSyncedFromTray,
  type CharacterConversion,
  type DesktopRuntimeStatus,
  type OutputMode,
  type ReplacementPair,
} from "@/lib/tauri";

export interface UseDesktopSyncOptions {
  isDemoMode: boolean;
  settingsStatus: "idle" | "saving" | "saved" | "error";
  dialogOpen: boolean;
  outputMode: OutputMode;
  conversionAvailable: boolean;
  getCurrentInput: () => string;
  cancelScheduledPersist: () => void;
  setEnabled: (enabled: string[]) => void;
  setReplacements: (replacements: ReplacementPair[]) => void;
  setConversion: (conversion: CharacterConversion) => void;
  scheduleFormat: (
    input: string,
    enabled: string[],
    delayOverride?: number,
    options?: { replacements?: ReplacementPair[]; conversion?: CharacterConversion },
  ) => void;
}

const DEFAULT_DESKTOP_STATUS: DesktopRuntimeStatus = {
  trayActive: false,
  trayError: null,
  hotkeyStatus: "disabled",
  hotkeyBinding: null,
  hotkeyError: null,
};

/** 管理桌面端托盘/热键运行态刷新与托盘预设切换事件单向同步（绝不回写 persistSettings）。 */
export function useDesktopSync({
  isDemoMode,
  settingsStatus,
  dialogOpen,
  outputMode,
  conversionAvailable,
  getCurrentInput,
  cancelScheduledPersist,
  setEnabled,
  setReplacements,
  setConversion,
  scheduleFormat,
}: UseDesktopSyncOptions): DesktopRuntimeStatus {
  const [desktopRuntimeStatus, setDesktopRuntimeStatus] =
    useState<DesktopRuntimeStatus>(DEFAULT_DESKTOP_STATUS);

  useEffect(() => {
    if (isDemoMode) return;
    let active = true;
    const refresh = () => {
      void getDesktopRuntimeStatus()
        .then((status) => {
          if (active) setDesktopRuntimeStatus(status);
        })
        .catch(() => {
          // 忽略运行态读取异常，避免影响主编辑流程。
        });
    };
    refresh();
    if (settingsStatus === "saved" || dialogOpen) {
      const timer = window.setTimeout(refresh, 150);
      return () => {
        active = false;
        window.clearTimeout(timer);
      };
    }
    return () => {
      active = false;
    };
  }, [isDemoMode, settingsStatus, dialogOpen]);

  const outputModeRef = useRef(outputMode);
  outputModeRef.current = outputMode;
  const conversionAvailableRef = useRef(conversionAvailable);
  conversionAvailableRef.current = conversionAvailable;
  const getCurrentInputRef = useRef(getCurrentInput);
  getCurrentInputRef.current = getCurrentInput;

  useEffect(() => {
    if (isDemoMode) return;
    let active = true;
    let unlisten: (() => void) | undefined;

    void onSettingsSyncedFromTray((snapshot) => {
      if (!active) return;
      cancelScheduledPersist();
      const nextConversion = conversionAvailableRef.current ? snapshot.conversion : "none";
      setEnabled(snapshot.enabled);
      setReplacements(snapshot.replacements);
      setConversion(nextConversion);
      if (outputModeRef.current === "realtime") {
        scheduleFormat(getCurrentInputRef.current(), snapshot.enabled, 0, {
          replacements: snapshot.replacements,
          conversion: nextConversion,
        });
      }
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [
    cancelScheduledPersist,
    isDemoMode,
    scheduleFormat,
    setConversion,
    setEnabled,
    setReplacements,
  ]);

  return desktopRuntimeStatus;
}
