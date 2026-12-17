import { resource, signal, Text, View } from "nsh";
import { type ApprovalEffect, type ApprovalMatchKind, type ApprovalMode, type ApprovalRule, ApprovalsDecoder } from "pairidaeza/native";
import { IconButton } from "../../../components/IconButton";
import { Notice } from "../../../components/Notice";
import { SectionHeading } from "../../../components/SectionHeading";
import { Segmented } from "../../../components/Segmented";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsRow } from "../../../components/SettingsRow";
import { toast } from "../../../components/Toast";
import { answer, errorText } from "../../../lib/requests";
import { AddRulePicker, type ApprovalRuleChoice } from "../components/AddRulePicker";
import { SpendingLimitSettings } from "../components/SpendingLimitSettings";
import {
  approvalModeFailure as accountModeFailure,
  approvalModeLoading as accountModeLoading,
  approvalSettings as accountSettings,
  loadApprovals,
  setMode,
} from "../state";

type Change =
  | { kind: "mode"; mode: ApprovalMode }
  | { kind: "rule"; rule: { effect: ApprovalEffect; matchKind: ApprovalMatchKind; matchValue: string }; replaces?: ApprovalRule }
  | { kind: "remove"; rule: ApprovalRule };

const EFFECTS: ApprovalEffect[] = ["always_allow", "require_approval", "deny"];
const ANY_SITE_RULE_VALUE = "*";
const APP_TOOL_RULE_PREFIX = "app-tool/";

const failures: Record<Change["kind"], string> = {
  mode: "Could not save Auto Review",
  rule: "Could not save rule",
  remove: "Could not remove rule",
};
const groupTitles: Record<ApprovalEffect, string> = { always_allow: "Always allow", require_approval: "Always ask", deny: "Blocked" };
const effectLabels: Record<ApprovalEffect, string> = { always_allow: "Allow", require_approval: "Ask", deny: "Block" };

const humanizeToolName = (name: string) => {
  const spaced = name.replace(/_/gu, " ").trim();
  if (!spaced) return name;
  const lower = spaced.toLowerCase();
  return lower.charAt(0).toUpperCase() + lower.slice(1);
};

const connectionToolActionLabel = (path: string) =>
  humanizeToolName(
    path
      .replace(/^tools(?=[.[])/u, "")
      .replace(/([a-z0-9])([A-Z])/gu, "$1 $2")
      .replace(/[.[\]"'-]+/gu, " "),
  );

function ruleTitle(rule: ApprovalRule): string {
  if (rule.matchKind === "site" && rule.matchValue === ANY_SITE_RULE_VALUE) return "Every site";
  if (rule.matchKind === "connection_tool") {
    const target = ApprovalsDecoder.connectionTool(rule.matchValue);
    if (target) return `${connectionToolActionLabel(target.path)} · ${target.connectionName}`;
  }
  if (rule.matchKind === "site") return rule.matchValue;
  if (rule.matchKind === "tool" && rule.matchValue.startsWith(APP_TOOL_RULE_PREFIX)) {
    const appTool = ApprovalsDecoder.appTool(rule.matchValue.slice(APP_TOOL_RULE_PREFIX.length));
    if (appTool) return `${humanizeToolName(appTool.app)} · ${humanizeToolName(appTool.tool)}`;
  }
  return humanizeToolName(rule.matchValue);
}

const rulePath = (rule: ApprovalRule) =>
  rule.matchKind === "connection_tool" ? ApprovalsDecoder.connectionTool(rule.matchValue)?.path : undefined;

const ruleApplies = (mode: ApprovalMode | undefined, effect: ApprovalEffect) => mode !== "never" || effect === "deny";

function ruleChoices(tools: readonly string[], rules: readonly ApprovalRule[]): ApprovalRuleChoice[] {
  const taken = new Set(rules.filter((rule) => rule.matchKind === "tool").map((rule) => rule.matchValue.toLowerCase()));
  return tools
    .filter((name) => !taken.has(name))
    .map((name): ApprovalRuleChoice => ({ matchKind: "tool", matchValue: name, label: humanizeToolName(name) }))
    .sort((a, b) => a.label.localeCompare(b.label));
}

function modeDetail(mode: ApprovalMode | undefined, checkerAvailable: boolean): string | null {
  if (mode === "auto" && !checkerAvailable) return "Add a model in Settings to use this.";
  if (mode === "auto") return "A model approves routine actions and asks you about the rest.";
  if (mode === "never") return "Asks only before purchases and the first use of your computer. Only Block rules apply.";
  if (mode === "ask") return "Asks before sending, spending or changing anything in your apps.";
  return null;
}

function RuleControls(props: { rule: ApprovalRule; disabled: boolean; onEffect: (effect: ApprovalEffect) => void; onRemove: () => void }) {
  return (
    <>
      <If when={props.rule.effects.length > 0}>
        <Segmented
          accessibilityLabel={ruleTitle(props.rule)}
          options={props.rule.effects.map((effect) => ({ value: effect, label: effectLabels[effect] }))}
          value={props.rule.effect}
          disabled={props.disabled}
          onChange={(effect) => {
            if (effect !== props.rule.effect) props.onEffect(effect);
          }}
        />
      </If>
      <IconButton destructive icon="trash" label={`Remove ${ruleTitle(props.rule)}`} disabled={props.disabled} onPress={props.onRemove} />
    </>
  );
}

export function ApprovalsSettings(props: { spaceId?: string } = {}) {
  const base = props.spaceId ? `/api/v1/spaces/${encodeURIComponent(props.spaceId)}/approvals` : "/api/v1/me/approvals";
  const spaceMode = props.spaceId
    ? resource(async ({ signal: abort }) => ApprovalsDecoder.mode(await answer(`${base}/mode`, "GET", undefined, abort)))
    : null;
  if (!spaceMode) loadApprovals();
  const approvalSettings = () => (spaceMode ? (spaceMode() ?? null) : accountSettings());
  const rules = resource(async ({ signal: abort }) => ApprovalsDecoder.rules(await answer(`${base}/rules`, "GET", undefined, abort)));
  const tools = resource(async ({ signal: abort }) =>
    ApprovalsDecoder.tools(await answer("/api/v1/approvals/tools", "GET", undefined, abort)),
  );
  const saving = signal(false);
  const loading = () =>
    rules.loading() || tools.loading() || (spaceMode ? spaceMode.loading() && spaceMode() === undefined : accountModeLoading());
  const loadFailed = () =>
    rules.error() !== undefined
      ? errorText(rules.error(), "Could not load approval rules")
      : tools.error() !== undefined
        ? errorText(tools.error(), "Could not load approval rules")
        : spaceMode
          ? spaceMode.error() !== undefined
            ? errorText(spaceMode.error(), "Could not load approval rules")
            : null
          : accountModeFailure();
  const mode = () => approvalSettings()?.mode;

  async function save(next: Change) {
    if (next.kind === "mode") {
      if (!spaceMode) return setMode(next.mode);
      spaceMode.mutate(ApprovalsDecoder.mode(await answer(`${base}/mode`, "PUT", { mode: next.mode })));
      return;
    }
    if (next.kind === "rule") {
      const saved = ApprovalsDecoder.rule(await answer(`${base}/rules`, "PUT", next.rule));
      rules.mutate([...(rules() ?? []).filter((other) => other.id !== saved.id && other.id !== next.replaces?.id), saved]);
      return;
    }
    await answer(`${base}/rules/${encodeURIComponent(next.rule.id)}`, "DELETE");
    rules.mutate((rules() ?? []).filter((other) => other.id !== next.rule.id));
  }

  async function change(next: Change) {
    if (saving()) return;
    saving.set(true);
    try {
      await save(next);
    } catch (error) {
      toast(errorText(error, failures[next.kind]));
    } finally {
      saving.set(false);
    }
  }

  return (
    <View testID="approval-settings" class="gap-8">
      <SettingsGroup>
        <SettingsRow
          first
          label="Mode"
          control={
            <Segmented
              accessibilityLabel="Mode"
              testID="approval-mode"
              options={[
                { value: "never" as ApprovalMode, label: "Never ask" },
                ...(approvalSettings()?.checkerAvailable || mode() === "auto" ? [{ value: "auto" as ApprovalMode, label: "Auto" }] : []),
                { value: "ask" as ApprovalMode, label: "Ask" },
              ]}
              value={mode() ?? null}
              disabled={loading() || saving() || !approvalSettings()}
              onChange={(next) => {
                if (next !== mode()) void change({ kind: "mode", mode: next });
              }}
            />
          }
        >
          <If when={modeDetail(mode(), approvalSettings()?.checkerAvailable ?? false)}>
            {(detail) => <Text class="-mt-1 text-[13px] text-muted-foreground">{detail()}</Text>}
          </If>
        </SettingsRow>
      </SettingsGroup>
      <If when={!props.spaceId}>
        <SpendingLimitSettings />
      </If>
      <View class="gap-4">
        <View class="flex-row items-center justify-between gap-3">
          <SectionHeading variant="heading">Rules</SectionHeading>
          <AddRulePicker
            choices={ruleChoices(tools() ?? [], rules() ?? [])}
            disabled={loading() || loadFailed() !== null || saving()}
            onPick={({ matchKind, matchValue }) =>
              void change({ kind: "rule", rule: { effect: "require_approval", matchKind, matchValue } })
            }
          />
        </View>
        <View class="gap-6">
          <Each of={EFFECTS} key={(effect) => effect}>
            {(effect) => (
              <If when={(rules() ?? []).some((rule) => rule.effect === effect())}>
                <View testID={`approval-rules-${effect()}`} class={ruleApplies(mode(), effect()) ? "" : "opacity-50"}>
                  <SettingsGroup title={groupTitles[effect()]}>
                    <Each of={(rules() ?? []).filter((rule) => rule.effect === effect())} key={(rule) => rule.id}>
                      {(rule, index) => (
                        <SettingsRow
                          first={index() === 0}
                          label={ruleTitle(rule())}
                          control={
                            <RuleControls
                              rule={rule()}
                              disabled={saving()}
                              onEffect={(next) =>
                                void change({
                                  kind: "rule",
                                  rule: { effect: next, matchKind: rule().matchKind, matchValue: rule().matchValue },
                                  replaces: rule(),
                                })
                              }
                              onRemove={() => void change({ kind: "remove", rule: rule() })}
                            />
                          }
                        >
                          <If when={rulePath(rule())}>{(path) => <Text class="text-[13px] text-muted-foreground">{path()}</Text>}</If>
                        </SettingsRow>
                      )}
                    </Each>
                  </SettingsGroup>
                </View>
              </If>
            )}
          </Each>
        </View>
      </View>
      <If when={loadFailed()}>{(message) => <Notice>{message()}</Notice>}</If>
    </View>
  );
}
