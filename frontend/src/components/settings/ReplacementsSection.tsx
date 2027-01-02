import { X } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { useReplacementValidation } from "@/hooks/useReplacementValidation";
import type { BuildCapabilities, CharacterConversion, ReplacementPair } from "@/lib/tauri";

interface ReplacementsSectionProps {
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
  buildCapabilities: BuildCapabilities;
  onReplacementsChange: (replacements: ReplacementPair[]) => void;
  onConversionChange: (conversion: CharacterConversion) => void;
}

/** 自定义字面量替换与可选简繁转换；顺序即执行顺序。 */
export function ReplacementsSection({
  replacements,
  conversion,
  buildCapabilities,
  onReplacementsChange,
  onConversionChange,
}: ReplacementsSectionProps) {
  const issues = useReplacementValidation(replacements);

  const updateReplacement = (index: number, patch: Partial<ReplacementPair>) => {
    onReplacementsChange(
      replacements.map((replacement, currentIndex) =>
        currentIndex === index ? { ...replacement, ...patch } : replacement,
      ),
    );
  };

  return (
    <section className="space-y-3" data-testid="text-transform-settings">
      <div>
        <h3 className="text-sm font-semibold">文本替换与转换</h3>
        <p className="mt-1 text-xs text-muted-foreground">
          默认字面量；开启正则后使用 Rust regex 语法，支持 $1、$&#123;name&#125;、$$。空来源会被忽略。
        </p>
      </div>

      <div className="space-y-2" data-testid="replacement-list">
        {replacements.map((replacement, index) => {
          const issue = issues.get(index);
          const regexCheckboxId = `replacement-regex-input-${index}`;
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: ReplacementPair has no stable ID in rules.yaml
            <div key={index} className="space-y-1">
              <div className="grid grid-cols-[auto_minmax(0,1fr)_minmax(0,1fr)_auto_auto] items-center gap-2">
                <Checkbox
                  checked={replacement.active}
                  onCheckedChange={(checked) => updateReplacement(index, { active: checked === true })}
                  aria-label={`启用替换 ${index + 1}`}
                  data-testid={`replacement-active-${index}`}
                />
                <input
                  value={replacement.from}
                  onChange={(event) => updateReplacement(index, { from: event.target.value })}
                  placeholder={replacement.is_regex ? "正则模式" : "来源"}
                  aria-label={`替换 ${index + 1} 来源`}
                  aria-invalid={issue ? "true" : undefined}
                  data-testid={`replacement-from-${index}`}
                  className={[
                    "h-9 min-w-0 rounded-md border bg-background px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    issue ? "border-destructive" : "border-input",
                  ].join(" ")}
                />
                <input
                  value={replacement.to}
                  onChange={(event) => updateReplacement(index, { to: event.target.value })}
                  placeholder={replacement.is_regex ? "替换模板（如 $1）" : "目标"}
                  aria-label={`替换 ${index + 1} 目标`}
                  data-testid={`replacement-to-${index}`}
                  className="h-9 min-w-0 rounded-md border border-input bg-background px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                />
                <label
                  htmlFor={regexCheckboxId}
                  className="flex shrink-0 cursor-pointer items-center gap-1 text-xs text-muted-foreground"
                >
                  <Checkbox
                    id={regexCheckboxId}
                    checked={replacement.is_regex === true}
                    onCheckedChange={(checked) =>
                      updateReplacement(index, { is_regex: checked === true ? true : undefined })
                    }
                    aria-label={`替换 ${index + 1} 正则模式`}
                    data-testid={`replacement-regex-${index}`}
                  />
                  <span>正则</span>
                </label>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  onClick={() => onReplacementsChange(replacements.filter((_, currentIndex) => currentIndex !== index))}
                  aria-label={`删除替换 ${index + 1}`}
                  data-testid={`replacement-remove-${index}`}
                >
                  <X />
                </Button>
              </div>
              {issue && (
                <p
                  className="pl-6 text-xs text-destructive"
                  role="alert"
                  data-testid={`replacement-error-${index}`}
                >
                  {issue.message}
                </p>
              )}
            </div>
          );
        })}
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() => onReplacementsChange([...replacements, { from: "", to: "", active: true }])}
          data-testid="replacement-add"
        >
          添加替换
        </Button>
      </div>

      <div className="space-y-1.5" data-testid="conversion-settings">
        <label htmlFor="conversion-select" className="block text-xs font-medium text-muted-foreground">
          简繁转换
        </label>
        <select
          id="conversion-select"
          value={conversion}
          onChange={(event) => onConversionChange(event.target.value as CharacterConversion)}
          data-testid="conversion-select"
          aria-label="简繁转换"
          className="h-9 w-full rounded-md border border-input bg-background px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring sm:max-w-72"
        >
          <option value="none">不转换</option>
          <option value="t2s" disabled={!buildCapabilities.simplifiedTradConversion}>繁体转简体</option>
          <option value="s2t" disabled={!buildCapabilities.simplifiedTradConversion}>简体转繁体</option>
          <option value="s2tw" disabled={!buildCapabilities.simplifiedTradConversion}>简体转台湾正体（仅字形）</option>
          <option value="tw2s" disabled={!buildCapabilities.simplifiedTradConversion}>台湾正体转简体（仅字形）</option>
          <option value="s2twp" disabled={!buildCapabilities.simplifiedTradConversion}>简体转台湾正体（含地区词）</option>
          <option value="tw2sp" disabled={!buildCapabilities.simplifiedTradConversion}>台湾正体转简体（含地区词）</option>
          <option value="s2hk" disabled={!buildCapabilities.simplifiedTradConversion}>简体转香港繁体</option>
          <option value="hk2s" disabled={!buildCapabilities.simplifiedTradConversion}>香港繁体转简体</option>
        </select>
        <p className="text-xs text-muted-foreground">
          {buildCapabilities.simplifiedTradConversion
            ? "当前构建已包含简繁转换能力。"
            : "当前构建未包含简繁转换能力；请使用 simplified-trad-conversion 构建。"}
        </p>
      </div>
    </section>
  );
}