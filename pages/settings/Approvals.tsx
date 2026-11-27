// Transcribed from rakazo apps/web/src/components/settings/ApprovalRulesSettings.tsx (scope="account").
import { Text, View } from "nsh";
import { defineNamespace } from "../../api";
import { AddRulePicker, type ApprovalRuleChoice } from "../../components/settings/AddRulePicker";
import { IconButton } from "../../components/ui/IconButton";
import { Segmented } from "../../components/ui/Segmented";
import { SettingsGroup } from "../../components/settings/SettingsGroup";
import { SettingsRow } from "../../components/settings/SettingsRow";
import {
  type SpendingLimit,
  SpendingLimitSettings,
  type SpendingPayment,
  type SpendingStatus,
} from "../../components/settings/SpendingLimitSettings";
import { isPending, type OpRecord, operations } from "../../ops";

type Mode = "never" | "auto" | "ask";
type Effect = "always_allow" | "require_approval" | "deny";
/** A rule names a tool, a site or (older) a category (rakazo `ActionApprovalRule`). */
type Rule = { effect: Effect; matchKind: "tool" | "site" | "category"; matchValue: string };

type ApprovalsState = {
  mode: Mode;
  checkerAvailable: boolean;
  rules: Rule[];
  /** The built-in tools a rule can name (rakazo `BUILTIN_TOOL_NAMES`). */
  tools: string[];
  /** The tools a person approves every time, so they cannot be allowed (rakazo `toolRequiresExplicitApproval`). */
  explicitApproval: Record<string, true>;
  spending: SpendingStatus;
  payments: SpendingPayment[];
};

const approvals = defineNamespace<ApprovalsState>("approvals", {
  mode: "ask",
  checkerAvailable: false,
  rules: [],
  tools: [],
  explicitApproval: {},
  spending: { shown: false, limit: null, spent: 0 },
  payments: [],
});
/** The approval mode, owned by the `approvals` namespace; other pages read it from here. */
export const approvalMode = approvals.field("mode");
const checkerAvailable = approvals.field("checkerAvailable");
const rules = approvals.field("rules");
const tools = approvals.field("tools");
const explicitApproval = approvals.field("explicitApproval");
const spending = approvals.field("spending");
const payments = approvals.field("payments");

const sameMatch = (a: Rule, b: Rule) => a.matchKind === b.matchKind && a.matchValue.toLowerCase() === b.matchValue.toLowerCase();
const ruleKey = (rule: Rule) => `${rule.matchKind}:${rule.matchValue.toLowerCase()}`;

// Approvals decide when bots ask before acting, so every change waits for the server (pessimistic): the control never moves ahead of it.
const setMode = (value: Mode) =>
  approvals.run({
    kind: "approvals.setMode",
    mode: "pessimistic",
    fields: ["mode"],
    apply: (s) => (s.mode === value ? s : { ...s, mode: value }),
  });
// Saving replaces any other effect on the same match (rakazo `putRule`).
const putRule = (kind: "approvals.addRule" | "approvals.setRuleEffect", rule: Rule) =>
  approvals.run({
    kind,
    target: ruleKey(rule),
    mode: "pessimistic",
    fields: ["rules"],
    apply: (s) => ({ ...s, rules: [...s.rules.filter((other) => !sameMatch(other, rule)), rule] }),
  });
const removeRule = (rule: Rule) =>
  approvals.run({
    kind: "approvals.removeRule",
    target: ruleKey(rule),
    mode: "pessimistic",
    fields: ["rules"],
    apply: (s) => ({
      ...s,
      rules: s.rules.filter((other) => !(other.matchKind === rule.matchKind && other.matchValue === rule.matchValue)),
    }),
  });
const setSpendingLimit = (limit: SpendingLimit | null) =>
  approvals.run({
    kind: "approvals.setSpendingLimit",
    mode: "pessimistic",
    fields: ["spending"],
    apply: (s) => ({ ...s, spending: { ...s.spending, limit, spent: limit ? s.spending.spent : 0 } }),
  });

const changeKinds = ["approvals.setMode", "approvals.addRule", "approvals.setRuleEffect", "approvals.removeRule"];
/** Any change to the mode or the rules is being saved. */
const saving = () => isPending({ kind: changeKinds });
const failures: Record<string, string> = {
  "approvals.setMode": "Could not save Auto Review",
  "approvals.addRule": "Could not save rule",
  "approvals.setRuleEffect": "Could not save rule",
  "approvals.removeRule": "Could not remove rule",
};
/** The newest failed change, as rakazo shows the last action's error. */
const failedChange = (): OpRecord | undefined =>
  operations()
    .filter((record) => record.status === "failed" && changeKinds.includes(record.kind))
    .at(-1);

// rakazo packages/core/src/runs/action-approval.ts:853-991
const EFFECTS: Effect[] = ["always_allow", "require_approval", "deny"];
const APP_TOOL_RULE_PREFIX = "app-tool/";
// rakazo packages/core/src/messages/events.ts:620
const humanizeToolName = (name: string) => {
  const spaced = name.replace(/_/g, " ").trim();
  if (!spaced) return name;
  const lower = spaced.toLowerCase();
  return lower.charAt(0).toUpperCase() + lower.slice(1);
};
/** A site reads as itself; a tool, app or older category by its name. */
function ruleLabel(rule: Rule): string {
  if (rule.matchKind === "site") return rule.matchValue;
  if (rule.matchKind === "tool" && rule.matchValue.startsWith(APP_TOOL_RULE_PREFIX)) {
    try {
      const parts: unknown = JSON.parse(rule.matchValue.slice(APP_TOOL_RULE_PREFIX.length));
      if (Array.isArray(parts) && typeof parts[1] === "string" && typeof parts[2] === "string") {
        return `${humanizeToolName(parts[1])} · ${humanizeToolName(parts[2])}`;
      }
    } catch (error) {
      if (!(error instanceof SyntaxError)) throw error;
    }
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
function RuleControls(props: { rule: Rule }) {
  const label = () => ruleLabel(props.rule);
  return (
    <>
      <If when={effectChoices(props.rule).length > 0}>
        <Segmented
          options={effectChoices(props.rule).map((effect) => ({ value: effect, label: ruleOptions[effect] }))}
          value={props.rule.effect}
          disabled={saving()}
          onChange={(effect) => {
            if (effect !== props.rule.effect) void putRule("approvals.setRuleEffect", { ...props.rule, effect });
          }}
        />
      </If>
      <IconButton destructive icon="trash" label={`Remove ${label()}`} disabled={saving()} onPress={() => void removeRule(props.rule)} />
    </>
  );
}

/** Approvals for the account (rakazo `ApprovalRulesSettings`, `scope="account"`). */
export function ApprovalsSettings() {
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
                // Auto needs an approval model; it stays listed while chosen so the choice is visible.
                ...(checkerAvailable() || approvalMode() === "auto" ? [{ value: "auto" as Mode, label: "Auto" }] : []),
                { value: "ask" as Mode, label: "Ask" },
              ]}
              value={approvalMode()}
              disabled={saving()}
              onChange={(next) => {
                if (next !== approvalMode()) void setMode(next);
              }}
            />
          }
        >
          <Text class="-mt-1 text-[13px] text-muted-foreground">{modeDetail()}</Text>
        </SettingsRow>
      </SettingsGroup>
      {/* Spending is the person's own across every Space, so it is set with the account's approvals. */}
      <SpendingLimitSettings
        status={spending()}
        payments={payments()}
        onSave={setSpendingLimit}
        op={{ kind: "approvals.setSpendingLimit" }}
      />
      <View class="self-start">
        <AddRulePicker
          choices={ruleChoices()}
          disabled={saving()}
          // An app or tool that already has a rule is not offered, so a pick always adds one.
          onPick={({ matchKind, matchValue }) => void putRule("approvals.addRule", { effect: "require_approval", matchKind, matchValue })}
        />
      </View>
      <Each of={EFFECTS} key={(effect) => effect}>
        {(effect) => (
          // Never ask runs everything a block does not stop, so these rules wait for another mode.
          <If when={rules().some((rule) => rule.effect === effect())}>
            <View class={ruleApplies(effect()) ? "" : "opacity-50"}>
              <SettingsGroup title={groupTitles[effect()]}>
                <Each of={rules().filter((rule) => rule.effect === effect())} key={ruleKey}>
                  {(rule, index) => (
                    <SettingsRow first={index() === 0} label={ruleLabel(rule())} control={<RuleControls rule={rule()} />} />
                  )}
                </Each>
              </SettingsGroup>
            </View>
          </If>
        )}
      </Each>
      <If when={failedChange()}>
        {(record) => (
          <Text role="alert" class="text-[13px] text-destructive">
            {failures[record().kind] ?? ""}
          </Text>
        )}
      </If>
    </>
  );
}
