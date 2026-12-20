import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";
import type { DesktopRuntimeStatus, TraySettings } from "@/lib/tauri";

interface TraySectionProps {
  tray: TraySettings;
  runtimeStatus: DesktopRuntimeStatus;
  isDemoMode: boolean;
  onChange: (next: TraySettings) => void;
}

/** 系统托盘与关闭行为设置区块（放入「编辑与输出」分类底部，M3-2-D6）。 */
export function TraySection({
  tray,
  runtimeStatus,
  isDemoMode,
  onChange,
}: TraySectionProps) {
  const closeDisabled = isDemoMode || !tray.enabled;

  return (
    <section
      className="space-y-2.5 border-t pt-5"
      data-testid="tray-settings"
      aria-label="系统托盘与关闭行为"
    >
      <div className="space-y-1">
        <h3 className="text-sm font-semibold">系统托盘与关闭行为</h3>
        <p className="text-xs text-muted-foreground">
          默认关闭。开启后可通过托盘菜单「立即排版剪贴板」或「退出文案净排」彻底退出。
        </p>
      </div>

      {isDemoMode && (
        <p
          className="rounded-md border border-dashed px-3 py-2 text-xs text-muted-foreground"
          data-testid="tray-demo-notice"
        >
          全局热键与系统托盘仅在桌面版可用，浏览器演示模式不可用。
        </p>
      )}

      <div className="space-y-1.5">
        <div className="flex w-fit items-center gap-2 rounded-md px-2 py-1.5 transition-colors hover:bg-accent">
          <Checkbox
            id="tray-enabled-toggle"
            checked={tray.enabled}
            disabled={isDemoMode}
            onCheckedChange={(checked) => {
              const enabled = checked === true;
              onChange({ enabled, close_to_tray: enabled ? tray.close_to_tray : false });
            }}
            data-testid="tray-enabled-toggle"
          />
          <Label htmlFor="tray-enabled-toggle" className="cursor-pointer text-sm">
            显示系统托盘图标
          </Label>
        </div>

        <div
          className={cn(
            "flex w-fit items-center gap-2 rounded-md px-2 py-1.5 transition-colors hover:bg-accent",
            closeDisabled && "opacity-50",
          )}
        >
          <Checkbox
            id="tray-close-toggle"
            checked={tray.enabled && tray.close_to_tray}
            disabled={closeDisabled}
            onCheckedChange={(checked) =>
              onChange({ ...tray, close_to_tray: tray.enabled && checked === true })
            }
            data-testid="tray-close-toggle"
          />
          <Label htmlFor="tray-close-toggle" className="cursor-pointer text-sm">
            关闭窗口时最小化到托盘
          </Label>
        </div>
      </div>

      {!isDemoMode && runtimeStatus.trayError && (
        <p
          className="text-xs text-amber-700 dark:text-amber-400"
          aria-live="polite"
          data-testid="tray-status-error"
        >
          {runtimeStatus.trayError}
        </p>
      )}
    </section>
  );
}
