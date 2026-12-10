import { signal, Text, View } from "nsh";
import { failureText } from "../../../components/FailureNote";
import { AddRulePicker, type ApprovalRuleChoice } from "../components/AddRulePicker";
import { IconButton } from "../../../components/IconButton";
import { Segmented } from "../../../components/Segmented";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsRow } from "../../../components/SettingsRow";
import { SpendingLimitSettings } from "../components/SpendingLimitSettings";
import { type ApprovalEffect, type ApprovalMode, type ApprovalRule, ApprovalsDecoder } from "pairidaeza/native";
import {
  approvalMode,
  checkerAvailable,
  explicitApproval,
  payments,
  putRule,
  removeRule,
  rules,
  setMode,
  setSpendingLimit,
  spending,
  tools,
} from "../state";
import { FailureNote } from "../../../components/FailureNote";

type Mode = ApprovalMode;
type Effect = ApprovalEffect;
type Rule = ApprovalRule;

const ruleKey = (rule: Rule) => `${rule.matchKind}:${rule.matchValue.toLowerCase()}`;

const EFFECTS: Effect[] = ["always_allow", "require_approval", "deny"];
const APP_TOOL_RULE_PREFIX = "app-tool/";
const humanizeToolName = (name: string) => {
  const spaced = name.replace(/_/gu, " ").trim();
  if (!spaced) return name;
  const lower = spaced.toLowerCase();
  return lower.charAt(0).toUpperCase() + lower.slice(1);
};
/** A site reads as itself; a tool, app or older category by its name. */
function ruleLabel(rule: Rule): string {
  if (rule.matchKind === "site") return rule.matchValue;
  if (rule.matchKind === "tool" && rule.matchValue.startsWith(APP_TOOL_RULE_PREFIX)) {
    const appTool = ApprovalsDecoder.appTool(rule.matchValue.slice(APP_TOOL_RULE_PREFIX.length));
    if (appTool) return `${humanizeToolName(appTool.app)} · ${humanizeToolName(appTool.tool)}`;
  }
  return humanizeToolName(rule.matchValue);
}
/** The effects a person can switch a rule to: an older category rule can only be removed, and a tool approved every time cannot be allowed. */
function effectChoices(rule: Rule): Effect[] {
  if (rule.matchKind === "category") return [];
  if (rule.matchKind === "tool" && explicitApproval()[rule.matchValue]) return EFFECTS.filter((effect) => effect !== "always_allow");
  return EFFECTS;
}
/** Never ask honours only blocks (rakazo `approvalRuleApplies`). */
const ruleApplies = (effect: Effect) => approvalMode() !== "never" || effect === "deny";
/** What the picker lists: every built-in tool that has no rule yet, by name. */
function ruleChoices(): ApprovalRuleChoice[] {
  const taken = new Set(
    rules()
      .filter((rule) => rule.matchKind === "tool")
      .map((rule) => rule.matchValue.toLowerCase()),
  );
  return tools()
    .filter((name) => !taken.has(name))
    .map((name): ApprovalRuleChoice => ({ matchKind: "tool", matchValue: name, label: humanizeToolName(name) }))
    .sort((a, b) => a.label.localeCompare(b.label));
}

const groupTitles: Record<Effect, string> = { always_allow: "Always allow", require_approval: "Always ask", deny: "Blocked" };
const ruleOptions: Record<Effect, string> = { always_allow: "Allow", require_approval: "Ask", deny: "Block" };

const modeDetail = () =>
  approvalMode() === "auto" && !checkerAvailable()
    ? "Add a model in Settings to use this."
    : approvalMode() === "auto"
      ? "A model approves routine actions and asks you about the rest."
      : approvalMode() === "never"
        ? "Asks only before purchases and the first use of your computer. Only Block rules apply."
        : "Asks before sending, spending or changing anything in your apps.";

/** The effects a rule can take, side by side, then remove (rakazo `RuleControls`). */
function RuleControls(props: { rule: Rule; saving: boolean; change: (action: () => Promise<void>) => void }) {
  const label = () => ruleLabel(props.rule);
  return (
    <>
      <If when={effectChoices(props.rule).length > 0}>
        <Segmented
          options={effectChoices(props.rule).map((effect) => ({ value: effect, label: ruleOptions[effect] }))}
          value={props.rule.effect}
          disabled={props.saving}
          onChange={(effect) => {
            if (effect !== props.rule.effect) props.change(() => putRule({ ...props.rule, effect }));
          }}
        />
      </If>
      <IconButton
        destructive
        icon="trash"
        label={`Remove ${label()}`}
        disabled={props.saving}
        onPress={() => props.change(() => removeRule(props.rule))}
      />
    </>
  );
}

/** Approvals for the account (rakazo `ApprovalRulesSettings`, `scope="account"`). */
export function ApprovalsSettings() {
  const saving = signal(false);
  const error = signal<string | null>(null);
  let retry: (() => Promise<void>) | undefined;
  const change = async (action: () => Promise<void>) => {
    if (saving()) return;
    saving.set(true);
    error.set(null);
    retry = action;
    try {
      await action();
      retry = undefined;
    } catch (cause) {
      error.set(failureText(cause));
    } finally {
      saving.set(false);
    }
  };
  return (
    <>
      <SettingsGroup>
        <SettingsRow
          first
          label="Mode"
          control={
            <Segmented
              options={[
                { value: "never" as Mode, label: "Never ask" },
                ...(checkerAvailable() || approvalMode() === "auto" ? [{ value: "auto" as Mode, label: "Auto" }] : []),
                { value: "ask" as Mode, label: "Ask" },
              ]}
              value={approvalMode()}
              disabled={saving()}
              onChange={(next) => {
                if (next !== approvalMode()) void change(() => setMode(next));
              }}
            />
          }
        >
          <Text class="-mt-1 text-[13px] text-muted-foreground">{modeDetail()}</Text>
        </SettingsRow>
      </SettingsGroup>
      <SpendingLimitSettings status={spending()} payments={payments()} onSave={setSpendingLimit} />
      <View class="self-start">
        <AddRulePicker
          choices={ruleChoices()}
          disabled={saving()}
          onPick={({ matchKind, matchValue }) => void change(() => putRule({ effect: "require_approval", matchKind, matchValue }))}
        />
      </View>
      <Each of={EFFECTS} key={(effect) => effect}>
        {(effect) => (
          <If when={rules().some((rule) => rule.effect === effect())}>
            <View class={ruleApplies(effect()) ? "" : "opacity-50"}>
              <SettingsGroup title={groupTitles[effect()]}>
                <Each of={rules().filter((rule) => rule.effect === effect())} key={ruleKey}>
                  {(rule, index) => (
                    <SettingsRow
                      first={index() === 0}
                      label={ruleLabel(rule())}
                      control={<RuleControls rule={rule()} saving={saving()} change={(action) => void change(action)} />}
                    />
                  )}
                </Each>
              </SettingsGroup>
            </View>
          </If>
        )}
      </Each>
      <If when={error()}>
        <FailureNote
          message={error() ?? ""}
          onDismiss={() => error.set(null)}
          onRetry={() => {
            if (retry) void change(retry);
          }}
        />
      </If>
    </>
  );
}
