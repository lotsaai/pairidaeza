// A bot's details: settings, routines, pages and computer, in tabs.
import { Scroll, signal, Text, View } from "nsh";
import { AlertDialog, Button, Tab, Tabs, TextView } from "nsh/base";
import { Input } from "../../../components/Input";
import { BotFace } from "../components/BotFace";
import { Choices } from "../components/Choices";
import { FailureNote } from "../../../components/FailureNote";
import { Field } from "../../../components/Field";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { SectionTitle } from "../../../components/SectionTitle";
import { Spinner } from "../../../components/Spinner";
import { NavRow } from "../../../components/NavRow";
import { SwitchRow } from "../../../components/SwitchRow";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { closePanel, wide } from "../../shell";
import { panelPageId, panelRoutineId, type PanelTab, panelTab } from "../panel";
import {
  addRoutine,
  botById,
  botSaveFailure,
  dismissBotSaveFailure,
  pagesOf,
  removeRoutine,
  type Routine,
  routineById,
  routinesOf,
  runRoutine,
  saveBotAgain,
  updateBot,
  updateRoutine,
} from "../state";
import type { Bot, ComputerMode } from "../definition";

const tabs: { value: PanelTab; label: string }[] = [
  { value: "settings", label: "Settings" },
  { value: "routines", label: "Routines" },
  { value: "pages", label: "Pages" },
  { value: "computer", label: "Computer" },
];

/** Why the bot's edits are not saved: a lost race keeps them on screen until a reload, any other failure sends them again on Try again. */
function BotSaveNote(props: { botId: string }) {
  const failure = () => botSaveFailure(props.botId);
  return (
    <FailureNote
      message={
        failure()?.code === "conflict"
          ? "Bot changed elsewhere. Reload to resolve the conflict; your edits remain here."
          : failure()
            ? failureText(failure())
            : null
      }
      onDismiss={() => dismissBotSaveFailure(props.botId)}
      onRetry={failure()?.code === "conflict" ? undefined : () => void saveBotAgain(props.botId)}
    />
  );
}

/** Back to a tab's list from one of its items. */
function BackTo(props: { label: string; onPress: () => void }) {
  return (
    <Button onPress={props.onPress} class="flex-row items-center gap-1 self-start rounded-full py-1 pe-3 hover:bg-accent">
      <Icon name="chevron-left" size={16} tone="muted-foreground" />
      <Text class="text-sm text-muted-foreground">{props.label}</Text>
    </Button>
  );
}

function SettingsTab(props: { bot: Bot }) {
  const name = signal(props.bot.name);
  const provider = signal(props.bot.model?.provider ?? "");
  const modelId = signal(props.bot.model?.id ?? "");
  const modelError = signal("");
  const saveModel = () => {
    const p = provider().trim();
    const id = modelId().trim();
    if (Boolean(p) !== Boolean(id)) {
      modelError.set("Enter both the provider and model ID, or clear both fields.");
      return;
    }
    modelError.set("");
    void updateBot(props.bot.id, { model: p && id ? { provider: p, id } : null });
  };
  return (
    <View class="gap-5">
      <Field label="Name">
        <Input
          accessibilityLabel="Bot name"
          maxLength={80}
          value={name()}
          onChange={({ value }) => {
            name.set(value);
            if (value.trim()) void updateBot(props.bot.id, { name: value });
          }}
        />
        <If when={!name().trim()}>
          <Text class="text-sm text-destructive">Enter a name to save this change.</Text>
        </If>
      </Field>
      <Field label="Instructions">
        <Input
          accessibilityLabel="Bot instructions"
          maxLength={20000}
          value={props.bot.instructions}
          onChange={({ value }) => void updateBot(props.bot.id, { instructions: value })}
          multiline
          placeholder="What this bot does and how"
          class="min-h-28"
        />
      </Field>
      <Field label="Model provider">
        <Input
          maxLength={80}
          value={provider()}
          onChange={({ value }) => provider.set(value)}
          onSubmit={saveModel}
          accessibilityLabel="Model provider"
          placeholder="Account default"
        />
      </Field>
      <Field label="Model ID">
        <Input
          maxLength={200}
          value={modelId()}
          onChange={({ value }) => modelId.set(value)}
          onSubmit={saveModel}
          accessibilityLabel="Model ID"
          placeholder="Account default"
        />
      </Field>
      <TextButton label="Set model" onPress={saveModel} />
      <Text class="text-sm text-muted-foreground">Enter both fields, or leave both empty for the account default.</Text>
      <If when={modelError()}>
        <Text class="text-sm text-destructive">{modelError()}</Text>
      </If>
      <SwitchRow
        label="Notify me when a task finishes"
        checked={props.bot.notifyOnFinish}
        onChange={(on) => void updateBot(props.bot.id, { notifyOnFinish: on })}
      />
      <BotSaveNote botId={props.bot.id} />
    </View>
  );
}

async function confirmDeleteRoutine(routine: Routine) {
  const { action } = await AlertDialog.show({
    title: `Delete "${routine.name}"?`,
    description: "It stops running. Past results stay in the chat.",
    actions: [
      { label: "Cancel", role: "cancel", id: "cancel" },
      { label: "Delete", role: "destructive", id: "delete" },
    ],
  });
  return action === "delete";
}

function RoutineEditor(props: { routine: Routine }) {
  const r = () => props.routine;
  const running = signal<"remove" | "run" | null>(null);
  const error = signal<string | null>(null);
  const change = async (patch: Partial<Omit<Routine, "id" | "botId">>) => {
    error.set(null);
    try {
      await updateRoutine(r().id, patch);
    } catch (failure) {
      error.set(failureText(failure));
    }
  };
  const remove = async () => {
    if (!(await confirmDeleteRoutine(r()))) return;
    running.set("remove");
    error.set(null);
    try {
      await removeRoutine(r().id);
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      running.set(null);
    }
  };
  const runNow = async () => {
    running.set("run");
    error.set(null);
    try {
      await runRoutine(r().id);
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      running.set(null);
    }
  };
  return (
    <View class="gap-5">
      <BackTo label="Routines" onPress={() => panelRoutineId.set(null)} />
      <Field label="Name">
        <Input value={r().name} onChange={({ value }) => void change({ name: value })} />
      </Field>
      <Field label="Instruction">
        <Input
          value={r().instruction}
          onChange={({ value }) => void change({ instruction: value })}
          multiline
          placeholder="What to do each time it runs"
          class="min-h-24"
        />
      </Field>
      <Field label="Schedule">
        <Input value={r().schedule} onChange={({ value }) => void change({ schedule: value })} />
      </Field>
      <SwitchRow label="Active" checked={r().active} onChange={(active) => void change({ active })} />
      <View class="gap-2">
        <SectionTitle>Recent runs</SectionTitle>
        <If when={r().runs.length > 0} else={<Text class="px-1 text-sm text-muted-foreground">Not run yet</Text>}>
          <Each of={r().runs} key={(run, i) => `${i}-${run}`}>
            {(run) => (
              <View class="flex-row items-center gap-2 px-1">
                <Icon name="check" size={14} tone="muted-foreground" />
                <Text class="text-sm text-foreground">{run()}</Text>
              </View>
            )}
          </Each>
        </If>
      </View>
      <FailureNote message={error()} onDismiss={() => error.set(null)} />
      <View class="flex-row justify-between">
        <TextButton
          variant="danger"
          icon="trash"
          label="Delete…"
          accessibilityLabel="Delete routine"
          loading={running() === "remove"}
          onPress={() => void remove()}
        />
        <TextButton label="Run now" loading={running() === "run"} busyLabel="Running…" onPress={() => void runNow()} />
      </View>
    </View>
  );
}

function RoutineList(props: { bot: Bot }) {
  const adding = signal(false);
  const error = signal<string | null>(null);
  /** A new routine opens in the editor once it is saved. */
  const add = async () => {
    adding.set(true);
    error.set(null);
    try {
      panelRoutineId.set((await addRoutine(props.bot.id)).id);
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      adding.set(false);
    }
  };
  return (
    <View class="gap-2">
      <Each of={routinesOf(props.bot.id)} key={(r) => r.id}>
        {(r) => (
          <NavRow
            variant="card"
            icon="clock"
            iconTone={r().active ? "foreground" : "muted-foreground"}
            label={r().name}
            detail={r().active ? r().schedule : "Paused"}
            onPress={() => panelRoutineId.set(r().id)}
          />
        )}
      </Each>
      <If when={routinesOf(props.bot.id).length === 0}>
        <Text class="px-1 py-2 text-sm text-muted-foreground">No routines yet. A routine runs an instruction on a schedule.</Text>
      </If>
      <Button
        onPress={() => void add()}
        disabled={adding()}
        busy={adding()}
        class="flex-row items-center justify-center gap-2 rounded-(--radius) border border-dashed border-border p-3 hover:bg-accent disabled:opacity-40"
      >
        <If when={adding()} else={<Icon name="plus" size={16} tone="muted-foreground" />}>
          <Spinner />
        </If>
        <Text class="text-sm text-muted-foreground">New routine</Text>
      </Button>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void add()} />
    </View>
  );
}

function RoutinesTab(props: { bot: Bot }) {
  return (
    <If when={routineById(panelRoutineId() ?? "")} else={<RoutineList bot={props.bot} />}>
      {(routine) => <RoutineEditor routine={routine()} />}
    </If>
  );
}

function PageView(props: { pageId: string; botId: string }) {
  const page = () => pagesOf(props.botId).find((p) => p.id === props.pageId);
  return (
    <View class="gap-4">
      <BackTo label="Pages" onPress={() => panelPageId.set(null)} />
      <View class="gap-1">
        <Text role="header" class="text-xl font-semibold text-foreground">
          {page()?.title}
        </Text>
        <Text class="text-sm text-muted-foreground">{`Updated ${page()?.updated ?? ""}`}</Text>
      </View>
      <TextView markdown={page()?.markdown ?? ""} selectable class="text-foreground" />
    </View>
  );
}

function PageList(props: { bot: Bot }) {
  return (
    <View class="gap-2">
      <Each of={pagesOf(props.bot.id)} key={(p) => p.id}>
        {(p) => (
          <NavRow
            variant="card"
            icon="file-text"
            label={p().title}
            detail={`Updated ${p().updated}`}
            onPress={() => panelPageId.set(p().id)}
          />
        )}
      </Each>
      <If when={pagesOf(props.bot.id).length === 0}>
        <Text class="px-1 py-2 text-sm text-muted-foreground">No pages yet. Pages are documents this bot keeps up to date.</Text>
      </If>
    </View>
  );
}

function PagesTab(props: { bot: Bot }) {
  return (
    <If when={panelPageId()} else={<PageList bot={props.bot} />}>
      {(id) => <PageView pageId={id()} botId={props.bot.id} />}
    </If>
  );
}

const computerModes: { value: ComputerMode; label: string; description: string }[] = [
  { value: "team", label: "Shared", description: "Uses the team's computer, with the apps and files everyone sees." },
  { value: "dedicated", label: "Private", description: "Gets a computer of its own that only this bot uses." },
];

function ComputerTab(props: { bot: Bot }) {
  return (
    <View class="gap-3">
      <View class="flex-row items-center gap-2 px-1">
        <Icon name="monitor" size={18} tone="muted-foreground" />
        <Text class="text-sm text-muted-foreground">Where this bot runs commands and browses.</Text>
      </View>
      <Choices
        options={computerModes}
        value={props.bot.computerMode}
        onChange={(computerMode) => void updateBot(props.bot.id, { computerMode })}
      />
      <BotSaveNote botId={props.bot.id} />
    </View>
  );
}

/** The panel's content for one bot; `onClose` hides it (or pops the phone's page). */
export function BotDetails(props: { botId: string; onClose: () => void }) {
  return (
    <If when={botById(props.botId)}>
      {(bot) => (
        <View class="flex-1 bg-background">
          <View class="flex-row items-center gap-3 px-4 pt-3 pb-2">
            <If when={!wide()}>
              <IconButton icon="chevron-left" label="Back" onPress={props.onClose} />
            </If>
            <BotFace bot={bot()} size={32} />
            <Text role="header" class="flex-1 truncate text-lg font-semibold text-foreground">
              {bot().name}
            </Text>
            <If when={wide()}>
              <IconButton icon="x" label="Close" onPress={props.onClose} />
            </If>
          </View>
          <Tabs class="flex-row gap-1 border-b border-border px-3" indicatorClass="bottom-0 h-[2px] bg-foreground">
            <Each of={tabs} key={(t) => t.value}>
              {(t) => (
                <Tab
                  selected={panelTab() === t().value}
                  onPress={() => {
                    panelTab.set(t().value);
                    panelRoutineId.set(null);
                    panelPageId.set(null);
                  }}
                  class="group px-3 py-2.5"
                >
                  <Text class="text-sm text-muted-foreground group-selected:font-medium group-selected:text-foreground">{t().label}</Text>
                </Tab>
              )}
            </Each>
          </Tabs>
          <Scroll class="flex-1" contentClass="p-4">
            {(() => {
              switch (panelTab()) {
                case "settings":
                  return (
                    <Each of={[bot()]} key={(item) => item.id}>
                      {(item) => <SettingsTab bot={item()} />}
                    </Each>
                  );
                case "routines":
                  return <RoutinesTab bot={bot()} />;
                case "pages":
                  return <PagesTab bot={bot()} />;
                case "computer":
                  return <ComputerTab bot={bot()} />;
              }
            })()}
          </Scroll>
        </View>
      )}
    </If>
  );
}

/** The phone's page for a bot. */
export function BotPage(props: { botId: string }) {
  return <BotDetails botId={props.botId} onClose={closePanel} />;
}
