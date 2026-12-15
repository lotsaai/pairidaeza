// A bot's details: settings, routines, pages and computer, in tabs.
import { computed, effect, locale, localeSettings, resource, Scroll, signal, Text, untracked, type ViewRef, View } from "nsh";
import { AlertDialog, Button, Tab, Tabs, TextView } from "nsh/base";
import { Disclosure } from "../../../components/Disclosure";
import { Input } from "../../../components/Input";
import { BotFace } from "../components/BotFace";
import { Choices } from "../components/Choices";
import { FailureNote } from "../../../components/FailureNote";
import { Field } from "../../../components/Field";
import { FilterChip } from "../../../components/FilterChip";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { SectionTitle } from "../../../components/SectionTitle";
import { Popover } from "../../../components/Popover";
import { SelectField } from "../../../components/SelectField";
import { Tooltip } from "../../../components/Tooltip";
import { Spinner } from "../../../components/Spinner";
import { NavRow } from "../../../components/NavRow";
import { SwitchRow } from "../../../components/SwitchRow";
import { TextButton } from "../../../components/TextButton";
import { TimeInput } from "../../../components/TimeInput";
import { failureText } from "../../../components/FailureNote";
import { RequestError } from "../../../lib/auth";
import { newId } from "../../../lib/id";
import { lastRunOf, messagesOf } from "../../../lib/transcripts";
import { closePanel, wide } from "../../shell";
import { panelModelFocus, panelPageId, panelRoutineId, type PanelTab, panelTab } from "../panel";
import {
  HOUR_STEPS,
  isHourStep,
  isMinuteStep,
  MINUTE_STEPS,
  type Schedule,
  SCHEDULE_KINDS,
  describeCrons,
  fromCrons,
  switchKind,
  toCron,
  type Weekday,
  WEEKDAYS,
} from "../schedule";
import {
  botById,
  botSaveFailure,
  createRoutine,
  deleteRoutine,
  dismissBotSaveFailure,
  pagesOf,
  reloadRoutines,
  ROUTINE_RUNS_FIRST_PAGE,
  ROUTINE_RUNS_PAGE,
  type Routine,
  routineById,
  type RoutineDraft,
  RoutineRefusal,
  type RoutineRun,
  routineRuns,
  routinesFailed,
  routinesOf,
  runRoutine,
  saveBotAgain,
  saveRoutine,
  revertBotModel,
  setRoutineActive,
  updateBot,
  useRoutines,
} from "../state";
import type { Bot, BotDefinition, ComputerMode } from "../definition";
import { errorText } from "../../../lib/requests";
import { useSpaceModelLock } from "../../spaces";
import type { ModelThinkingLevel as ThinkingLevel } from "pairidaeza/native";
import {
  botModelKey,
  botModelOf,
  botModelState,
  catalog,
  ChatModelPicker,
  connectedModelChoices,
  connections,
  credentialForModel,
  modelDefaultThinking,
  modelOptionKey,
  modelSetup,
  modelThinkingLevels,
  parseModelOptionKey,
  roleCatalog,
  thinkingLabel,
} from "../../models";

/** Opens the chat `chatId` at its message `messageId`. */
type OpenMessage = (chatId: string, messageId: string) => void;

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

/** The model row and, when the model offers levels, a Thinking row under it: each change saves at once; a refusal puts back what the server holds and says why. Under a space's model lock the
 * row names the locked model, cannot change, and the bot's model is left as it is. */
function ModelRow(props: { bot: Bot; buttonRef: (node: ViewRef) => void }) {
  const locked = useSpaceModelLock(() => props.bot.spaceId);
  const lockedLabel = () => {
    const lock = locked();
    return lock
      ? (catalog().find((entry) => entry.provider === lock.provider && entry.id === lock.modelId)?.label ?? lock.modelId)
      : undefined;
  };
  const state = () =>
    botModelState({ credentials: connections(), catalog: roleCatalog("main"), me: modelSetup(), modelKey: botModelKey(props.bot.model) });
  const error = signal<string | null>(null);
  const save = (patch: Pick<BotDefinition, "model" | "thinkingLevel">) => {
    error.set(null);
    void updateBot(props.bot.id, patch).catch((cause) => {
      // A refusal puts back what the server holds; an unreached server keeps the change for the save note's Try again.
      if (!(cause instanceof RequestError && cause.code === "http" && (cause.status ?? 500) < 500)) return;
      revertBotModel(props.bot.id);
      error.set(errorText(cause, "Could not save"));
    });
  };
  return (
    <View>
      <ChatModelPicker
        testID="bot-model"
        buttonRef={props.buttonRef}
        choices={state().choices}
        value={state().shownKey}
        disabled={lockedLabel() !== undefined}
        selectedLabel={lockedLabel()}
        onChange={(key) => {
          const picked = state().pickedModelKey(key);
          // A new model starts on its own default thinking level.
          if (picked !== undefined) save({ model: botModelOf(picked), thinkingLevel: null });
        }}
      />
      <If when={state().thinkingLevels.length > 0 && lockedLabel() === undefined}>
        <View class="min-h-12 flex-row items-center justify-between gap-3">
          <Text class="text-base text-foreground">Thinking</Text>
          <SelectField
            label="Thinking"
            class="w-fit"
            items={state().thinkingLevels.map((level) => ({ value: level, title: thinkingLabel(level) }))}
            value={props.bot.thinkingLevel ?? state().defaultThinkingLevel}
            onChange={(level) => {
              const next = state().thinkingLevels.find((entry) => entry === level);
              if (next) save({ model: props.bot.model, thinkingLevel: state().savedThinkingLevel(next) });
            }}
          />
        </View>
      </If>
      <If when={error()}>{(message) => <Text class="mt-2 text-sm text-destructive">{message()}</Text>}</If>
    </View>
  );
}

/** The bot's name, then its Settings, folded away until opened: the model row first, then the rest. A
 * model deep link (`panelModelFocus`) opens them and focuses the model row. */
function SettingsTab(props: { bot: Bot }) {
  const name = signal(props.bot.name);
  const settingsOpen = signal(false);
  const focusRequests = signal(0);
  let modelButton: ViewRef | undefined;
  effect(() => {
    if (!panelModelFocus()) return;
    untracked(() => {
      panelModelFocus.set(false);
      settingsOpen.set(true);
      focusRequests.update((n) => n + 1);
    });
  });
  // A control inside a folded section cannot take the focus, so it moves once the section shows.
  effect(() => {
    if (focusRequests() === 0 || !settingsOpen()) return;
    modelButton?.reveal({ vertical: "nearest" });
    modelButton?.focus();
  });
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
      <View testID="bot-settings-advanced">
        <Disclosure
          variant="summary"
          label="Settings"
          labelClass="text-sm font-medium text-muted-foreground"
          open={settingsOpen()}
          onToggle={() => settingsOpen.update((open) => !open)}
        >
          {/* Stays in the tree while folded, so an instructions draft survives folding it away. */}
          <View class="gap-5 pt-2">
            <ModelRow bot={props.bot} buttonRef={(node) => (modelButton = node)} />
            <SwitchRow
              label="Notify me when a task finishes"
              checked={props.bot.notifyOnFinish}
              onChange={(on) => void updateBot(props.bot.id, { notifyOnFinish: on })}
            />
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
          </View>
        </Disclosure>
      </View>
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

/** The line a refused routine write shows: the server's own words when it refused the change, the conflict when another device saved
 * first, else the request's failure. */
function routineFailureText(error: Error | string): string {
  if (error instanceof RoutineRefusal) return error.message;
  if (error instanceof RequestError && error.code === "conflict") {
    return "This routine changed on another device. Your edits are still here; Try again saves them over it.";
  }
  return failureText(error);
}

/** A read that failed, with the way to read again. */
function LoadFailure(props: { message: string; onRetry: () => void }) {
  return (
    <View class="flex-row flex-wrap items-center gap-2">
      <Text role="alert" class="text-sm text-destructive">
        {props.message}
      </Text>
      <TextButton label="Try again" variant="ghost" onPress={props.onRetry} />
    </View>
  );
}

/** The preset's own fields under Repeats: how often, which days, what time. */
function ScheduleFields(props: { schedule: Schedule; onChange: (schedule: Schedule) => void }) {
  const kind = computed(() => props.schedule.kind);
  const time = () => ("time" in props.schedule ? props.schedule.time : null);
  const days = () => (props.schedule.kind === "weekly" ? props.schedule.days : null);
  const steps = () => {
    const s = props.schedule;
    if (s.kind === "everyMinutes")
      return { n: s.n, items: MINUTE_STEPS.map((n) => ({ value: String(n), title: n === 1 ? "1 minute" : `${n} minutes` })) };
    if (s.kind === "everyHours")
      return { n: s.n, items: HOUR_STEPS.map((n) => ({ value: String(n), title: n === 1 ? "1 hour" : `${n} hours` })) };
    return null;
  };
  const setStep = (value: string) => {
    const s = props.schedule;
    const n = Number(value);
    if (s.kind === "everyMinutes" && isMinuteStep(n)) props.onChange({ kind: s.kind, n });
    if (s.kind === "everyHours" && isHourStep(n)) props.onChange({ kind: s.kind, n });
  };
  const setTime = (value: string) => {
    const s = props.schedule;
    if ("time" in s) props.onChange({ ...s, time: value });
  };
  const toggleDay = (day: Weekday) => {
    const s = props.schedule;
    if (s.kind !== "weekly") return;
    const next = s.days.includes(day) ? s.days.filter((d) => d !== day) : [...s.days, day];
    // A weekly routine runs on one day at least: the last chosen day stays.
    if (next.length > 0) props.onChange({ ...s, days: next });
  };
  return (
    <View class="gap-3">
      <SelectField
        label="Repeats"
        items={[...SCHEDULE_KINDS]}
        value={kind()}
        onChange={(value) => {
          const next = SCHEDULE_KINDS.find((k) => k.value === value)?.value;
          if (next) props.onChange(switchKind(props.schedule, next));
        }}
      />
      <If when={steps()}>{(step) => <SelectField label="Every" items={step().items} value={String(step().n)} onChange={setStep} />}</If>
      <If when={days()}>
        {(chosen) => (
          <View class="flex-row flex-wrap gap-1.5">
            <Each of={WEEKDAYS} key={(w) => w.day}>
              {(w) => <FilterChip label={w().label} selected={chosen().includes(w().day)} onPress={() => toggleDay(w().day)} />}
            </Each>
          </View>
        )}
      </If>
      <If when={props.schedule.kind === "monthly" ? props.schedule.day : null}>
        {(day) => (
          <SelectField
            label="Day of the month"
            items={Array.from({ length: 31 }, (_, i) => ({ value: String(i + 1), title: `Day ${i + 1}` }))}
            value={String(day())}
            onChange={(value) => {
              const s = props.schedule;
              if (s.kind === "monthly") props.onChange({ ...s, day: Number(value) });
            }}
          />
        )}
      </If>
      <If when={time()}>{(at) => <TimeInput label="Time" value={at()} onChange={setTime} />}</If>
    </View>
  );
}

/** How each status of a routine's run reads in its history, and its tone, as Activity says them. */
const runStatuses: Record<RoutineRun["status"], { label: string; tone: string }> = {
  queued: { label: "Queued", tone: "text-foreground" },
  leased: { label: "Starting", tone: "text-foreground" },
  running: { label: "Running", tone: "text-foreground" },
  waitingInput: { label: "Needs input", tone: "text-warning" },
  waitingTakeover: { label: "Needs takeover", tone: "text-warning" },
  completed: { label: "Done", tone: "text-success" },
  failed: { label: "Failed", tone: "text-destructive" },
  cancelled: { label: "Cancelled", tone: "text-muted-foreground" },
};

/** When a run was queued: the time its UUIDv7 identifier holds. */
const queuedAt = (run: Pick<RoutineRun, "id">) => Number.parseInt(run.id.replaceAll("-", "").slice(0, 12), 16);

/** When a run happened, in the reader's own time (a routine's zone may be one the app cannot format in), with the year only outside
 * this one. */
function runWhen(run: RoutineRun): string {
  const at = new Date(queuedAt(run));
  const sameYear = at.getFullYear() === new Date().getFullYear();
  return at.toLocaleString(locale(), {
    month: "short",
    day: "numeric",
    ...(sameYear ? {} : { year: "numeric" }),
    hour: "numeric",
    minute: "2-digit",
  });
}

/** "Started 2h late" for a scheduled run queued after its slot, in its largest whole unit; null when it ran on time. */
function lateLabel(run: RoutineRun): string | null {
  if (!run.late || !run.slotAt) return null;
  const minutes = Math.floor((queuedAt(run) - Date.parse(run.slotAt)) / 60_000);
  if (minutes < 60) return `Started ${minutes}m late`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `Started ${hours}h late`;
  return `Started ${Math.floor(hours / 24)}d late`;
}

/** One run in a routine's history: when, how late, its status unless it completed ("No reply" for one that wrote nothing), and why it
 * failed. A run that wrote a message opens it. */
function RoutineRunRow(props: { run: RoutineRun; onOpen: (messageId: string) => void }) {
  const status = () => runStatuses[props.run.status];
  const line = () => (
    <View class="flex-row items-center gap-3">
      <Text class="text-sm text-foreground">{runWhen(props.run)}</Text>
      <If when={lateLabel(props.run)}>{(late) => <Text class="text-sm text-muted-foreground">{late()}</Text>}</If>
      <View class="flex-1" />
      <If when={props.run.status !== "completed"}>
        <Text class={`text-sm ${status().tone}`}>{status().label}</Text>
      </If>
      <If when={props.run.status === "completed" && !props.run.firstMessageId}>
        <Text class="text-sm text-muted-foreground">No reply</Text>
      </If>
      <If when={props.run.firstMessageId}>
        <Icon name="chevron-right" size={16} tone="muted-foreground" />
      </If>
    </View>
  );
  return (
    <View class="border-b border-border">
      <If when={props.run.firstMessageId} else={<View class="px-2 py-2">{line()}</View>}>
        {(messageId) => (
          <Button
            accessibilityLabel={`Open message, ${runWhen(props.run)}, ${status().label}`}
            onPress={() => props.onOpen(messageId())}
            class="rounded-(--radius) px-2 py-2 hover:bg-accent active:bg-accent"
          >
            {line()}
          </Button>
        )}
      </If>
      <If when={props.run.status === "failed" ? props.run.error : null}>
        {(error) => <Text class="px-2 pb-2 text-sm text-destructive">{error().summary}</Text>}
      </If>
    </View>
  );
}

/** A routine's runs, newest first: a short first page, then fuller older pages. A routine that never ran shows none. The newest page
 * is read again as the routine's chat hears of its runs and messages, and when `ran` changes (Run now). */
function RoutineHistory(props: { routine: Routine; ran: number; onOpenMessage: OpenMessage }) {
  const chat = () => props.routine.threadId;
  const heard = () => {
    const run = lastRunOf(chat());
    return `${props.routine.id}|${props.ran}|${run?.id ?? ""}:${run?.status ?? ""}|${messagesOf(chat()).at(-1)?.id ?? ""}`;
  };
  const newest = resource(heard, (_heard, { signal: abort }) => routineRuns(props.routine.id, null, abort));
  const older = signal<RoutineRun[]>([]);
  const olderRead = signal<"idle" | "loading" | "failed" | "done">("idle");
  const runs = computed(() => {
    const first = newest() ?? [];
    const shown = new Set(first.map((r) => r.id));
    return [...first, ...older().filter((r) => !shown.has(r.id))];
  });
  // A full first page may have older runs behind it; an older page that is not full is the last.
  const more = () => olderRead() !== "done" && (older().length > 0 || (newest()?.length ?? 0) >= ROUTINE_RUNS_FIRST_PAGE);
  const failed = () => (newest.state() === "errored" && !newest()) || olderRead() === "failed";
  const showOlder = async () => {
    const last = runs().at(-1);
    if (!last) return;
    olderRead.set("loading");
    try {
      const page = await routineRuns(props.routine.id, last.id);
      older.update((all) => [...all, ...page]);
      olderRead.set(page.length < ROUTINE_RUNS_PAGE ? "done" : "idle");
    } catch {
      olderRead.set("failed");
    }
  };
  return (
    <If when={failed() || newest() === undefined || runs().length > 0}>
      <View class="gap-2">
        <SectionTitle>Run history</SectionTitle>
        <If when={failed()}>
          <View class="items-start gap-1">
            <Text role="alert" class="text-sm text-destructive">
              Could not load run history
            </Text>
            <If when={olderRead() !== "failed"}>
              <TextButton variant="ghost" label="Try again" onPress={() => newest.refetch()} />
            </If>
          </View>
        </If>
        <If
          when={newest()}
          else={
            <If when={!failed()}>
              <Spinner />
            </If>
          }
        >
          <View>
            <Each of={runs()} key={(run) => run.id}>
              {(run) => <RoutineRunRow run={run()} onOpen={(messageId) => props.onOpenMessage(chat(), messageId)} />}
            </Each>
          </View>
        </If>
        <If when={more()}>
          <TextButton
            variant="ghost"
            label="Load older runs"
            loading={olderRead() === "loading"}
            busyLabel="Loading…"
            onPress={() => void showOlder()}
          />
        </If>
      </View>
    </If>
  );
}

/** A routine's own model and thinking level as the editor holds them: "" runs it on the bot's model, and "" thinks at the model's
 * default. */
type RoutineModelDraft = { modelKey: string; thinkingLevel: ThinkingLevel | "" };

/** The Advanced popover that picks a model and thinking level for the routine. Its other rows
 * (Run in the chat, Remember reported and skipped items, Use my computer) are settings these routines do not have. */
function RoutineModelSettings(props: { draft: RoutineModelDraft; onChange: (next: RoutineModelDraft) => void }) {
  const open = signal(false);
  const modelOptions = () => connectedModelChoices(connections(), roleCatalog("main"));
  const selectedModel = () => (props.draft.modelKey ? parseModelOptionKey(props.draft.modelKey) : null);
  const thinking = () => {
    const model = selectedModel();
    if (!model) return { options: [], defaultLevel: "medium" as ThinkingLevel };
    const entry = roleCatalog("main").find((item) => item.provider === model.provider && item.id === model.modelId);
    const credential = credentialForModel(connections(), model.provider, model.modelId);
    const options = modelThinkingLevels(credential, entry?.thinkingLevels, model.modelId);
    return { options, defaultLevel: modelDefaultThinking(credential, model.modelId, options) };
  };
  const modelItems = () => [
    { value: "", title: "Bot's model" },
    ...(props.draft.modelKey && !modelOptions().some((option) => option.key === props.draft.modelKey)
      ? [{ value: props.draft.modelKey, title: selectedModel()?.modelId ?? props.draft.modelKey }]
      : []),
    ...modelOptions().map((option) => ({ value: option.key, title: option.label })),
  ];
  return (
    <Popover
      open={open()}
      onOpenChange={({ open: next }) => open.set(next)}
      placement="bottom"
      align="end"
      trigger={
        <Button
          accessibilityLabel="Advanced"
          tooltip={<Tooltip label="Advanced" />}
          class="ms-auto size-7 items-center justify-center rounded-full hover:bg-accent active:bg-accent"
        >
          <Icon name="sliders-horizontal" size={16} tone="muted-foreground" />
          <If when={props.draft.modelKey}>
            <View class="absolute end-1 top-1 size-1.5 rounded-full bg-muted-foreground" />
          </If>
        </Button>
      }
    >
      <View class="w-96 max-w-full gap-5 p-4">
        <Field label="Model">
          <SelectField
            label="Model"
            class="w-full"
            items={modelItems()}
            value={props.draft.modelKey}
            onChange={(modelKey) => props.onChange({ modelKey, thinkingLevel: "" })}
          />
        </Field>
        <If when={thinking().options.length > 0}>
          <Field label="Thinking">
            <SelectField
              label="Thinking"
              class="w-full"
              items={[
                { value: "", title: `Default (${thinkingLabel(thinking().defaultLevel)})` },
                ...thinking().options.map((level) => ({ value: level, title: thinkingLabel(level) })),
              ]}
              value={props.draft.thinkingLevel}
              onChange={(level) =>
                props.onChange({ ...props.draft, thinkingLevel: thinking().options.find((option) => option === level) ?? "" })
              }
            />
          </Field>
        </If>
      </View>
    </Popover>
  );
}

/** What the editor is doing: one write at a time, so a save and a switch never race for the routine's revision. */
type RoutinePending = "save" | "active" | "run" | "delete";

/** A routine's editor; with no `routine`, a new one that `onCreated` hears once saved. */
function RoutineEditor(props: {
  botId: string;
  routine?: Routine;
  onBack: () => void;
  onCreated: (routine: Routine) => void;
  onOpenMessage: OpenMessage;
}) {
  // The draft starts from the routine as it is now; later saves and other devices' changes leave what the person typed.
  const start = props.routine;
  const name = signal(start?.name ?? "");
  const instruction = signal(start?.instruction ?? "");
  const schedule = signal<Schedule | null>(start ? fromCrons(start.crons) : { kind: "daily", time: "09:00" });
  const timezone = start?.timezone ?? localeSettings().timeZone;
  const modelDraft = signal<RoutineModelDraft>({
    modelKey: start?.modelProvider && start.modelId ? modelOptionKey(start.modelProvider, start.modelId) : "",
    thinkingLevel: start?.thinkingLevel ?? "",
  });
  const activeDraft = signal(true);
  const tried = signal(false);
  const pending = signal<RoutinePending | null>(null);
  const failure = signal<{ message: string; retry?: () => void } | null>(null);
  /** The id of a Run now that has not been answered: trying again sends the same run, which the server runs once. */
  const runId = signal<string | null>(null);
  const ran = signal(0);
  const nameError = () => (tried() && !name().trim() ? "Enter a name." : null);
  const instructionError = () => (tried() && !instruction().trim() ? "Enter what the bot should do." : null);
  const active = () => props.routine?.active ?? activeDraft();

  /** Runs one write, showing it pending and its failure line, which offers `retry` when given. */
  const write = async (kind: RoutinePending, work: () => Promise<void>, retry?: () => void) => {
    pending.set(kind);
    failure.set(null);
    try {
      await work();
    } catch (error) {
      failure.set({ message: routineFailureText(error instanceof Error ? error : String(error)), retry });
    } finally {
      pending.set(null);
    }
  };
  const save = async () => {
    tried.set(true);
    if (nameError() || instructionError()) return;
    const current = schedule();
    const routine = props.routine;
    // The routine's model as the server takes it; an update sends it only when it changed.
    const model = modelDraft().modelKey ? parseModelOptionKey(modelDraft().modelKey) : null;
    const routineModel = {
      modelProvider: model?.provider ?? null,
      modelId: model?.modelId ?? null,
      thinkingLevel: model ? modelDraft().thinkingLevel || null : null,
    };
    const modelChanged = routine
      ? routineModel.modelProvider !== (routine.modelProvider ?? null) ||
        routineModel.modelId !== (routine.modelId ?? null) ||
        routineModel.thinkingLevel !== (routine.thinkingLevel ?? null)
      : model !== null;
    const draft: RoutineDraft = {
      name: name().trim(),
      instruction: instruction().trim(),
      crons: current ? [toCron(current)] : (props.routine?.crons ?? []),
      timezone,
      active: active(),
      ...(modelChanged ? routineModel : {}),
    };
    await write(
      "save",
      async () => {
        if (routine) await saveRoutine(routine.id, draft);
        else props.onCreated(await createRoutine(props.botId, draft));
      },
      () => void save(),
    );
  };
  const toggle = async (on: boolean) => {
    const routine = props.routine;
    if (!routine) {
      activeDraft.set(on);
      return;
    }
    await write("active", () => setRoutineActive(routine.id, on));
  };
  const runNow = async () => {
    const routine = props.routine;
    if (!routine) return;
    const id = runId() ?? newId();
    runId.set(id);
    await write(
      "run",
      async () => {
        await runRoutine(routine.id, id);
        runId.set(null);
        ran.update((n) => n + 1);
      },
      () => void runNow(),
    );
  };
  const remove = async () => {
    const routine = props.routine;
    if (!routine || !(await confirmDeleteRoutine(routine))) return;
    await write("delete", async () => {
      await deleteRoutine(routine.id);
      props.onBack();
    });
  };
  return (
    <View class="gap-5">
      <BackTo label="Routines" onPress={props.onBack} />
      <Field label="Name">
        <Input
          accessibilityLabel="Routine name"
          maxLength={200}
          value={name()}
          onChange={({ value }) => name.set(value)}
          placeholder="Daily summary"
        />
        <If when={nameError()}>{(error) => <Text class="text-sm text-destructive">{error()}</Text>}</If>
      </Field>
      <Field label="Instruction">
        <Input
          accessibilityLabel="Routine instruction"
          value={instruction()}
          onChange={({ value }) => instruction.set(value)}
          multiline
          placeholder="What to do each time it runs"
          class="min-h-24"
        />
        <If when={instructionError()}>{(error) => <Text class="text-sm text-destructive">{error()}</Text>}</If>
      </Field>
      <View class="gap-2">
        <View class="flex-row items-center gap-2">
          <Text class="text-sm leading-none font-medium text-muted-foreground">Schedule</Text>
          <RoutineModelSettings draft={modelDraft()} onChange={(next) => modelDraft.set(next)} />
        </View>
        <If
          when={schedule()}
          else={
            <Text class="text-sm text-foreground">{`Runs on ${props.routine?.crons.join(", ") ?? ""}. This schedule was set elsewhere and can't be changed here.`}</Text>
          }
        >
          {(current) => <ScheduleFields schedule={current()} onChange={(next) => schedule.set(next)} />}
        </If>
        <Text class="text-sm text-muted-foreground">{`Times are in ${timezone}.`}</Text>
      </View>
      <SwitchRow label="Active" checked={active()} disabled={pending() !== null} onChange={(on) => void toggle(on)} />
      <If when={props.routine?.pausedAt}>
        <Text class="text-sm text-muted-foreground">
          Paused after its runs failed the same way five times in a row. Turn it on to try again.
        </Text>
      </If>
      <FailureNote message={failure()?.message} onDismiss={() => failure.set(null)} onRetry={failure()?.retry} />
      <View class="flex-row flex-wrap items-center justify-between gap-2">
        <If when={props.routine}>
          <TextButton
            variant="danger"
            icon="trash"
            label="Delete…"
            accessibilityLabel="Delete routine"
            disabled={pending() !== null && pending() !== "delete"}
            loading={pending() === "delete"}
            onPress={() => void remove()}
          />
        </If>
        <View class="ms-auto flex-row gap-2">
          <If when={props.routine}>
            <TextButton
              icon="play"
              label="Run now"
              disabled={pending() !== null && pending() !== "run"}
              loading={pending() === "run"}
              busyLabel="Starting…"
              onPress={() => void runNow()}
            />
          </If>
          <TextButton
            variant="primary"
            label={props.routine ? "Save" : "Create routine"}
            disabled={pending() !== null && pending() !== "save"}
            loading={pending() === "save"}
            busyLabel="Saving…"
            onPress={() => void save()}
          />
        </View>
      </View>
      <If when={props.routine}>{(routine) => <RoutineHistory routine={routine()} ran={ran()} onOpenMessage={props.onOpenMessage} />}</If>
    </View>
  );
}

function RoutineList(props: { botId: string; onNew: () => void }) {
  return (
    <View class="gap-2">
      <If
        when={routinesOf(props.botId)}
        else={
          <If when={routinesFailed(props.botId)} else={<Spinner />}>
            <LoadFailure message="Couldn't load the routines." onRetry={() => reloadRoutines()} />
          </If>
        }
      >
        {(routines) => (
          <>
            <Each of={[...routines()]} key={(r) => r.id}>
              {(r) => (
                <NavRow
                  variant="card"
                  icon="clock"
                  iconTone={r().active ? "foreground" : "muted-foreground"}
                  label={r().name}
                  detail={r().active ? describeCrons(r().crons) : r().pausedAt ? "Paused after failing" : "Paused"}
                  onPress={() => panelRoutineId.set(r().id)}
                />
              )}
            </Each>
            <If when={routines().length === 0}>
              <Text class="px-1 py-2 text-sm text-muted-foreground">No routines yet. A routine runs an instruction on a schedule.</Text>
            </If>
          </>
        )}
      </If>
      <Button
        onPress={props.onNew}
        class="flex-row items-center justify-center gap-2 rounded-(--radius) border border-dashed border-border p-3 hover:bg-accent"
      >
        <Icon name="plus" size={16} tone="muted-foreground" />
        <Text class="text-sm text-muted-foreground">New routine</Text>
      </Button>
    </View>
  );
}

function RoutinesTab(props: { botId: string; onOpenMessage: OpenMessage }) {
  useRoutines(props.botId);
  const creating = signal(false);
  const open = () => routineById(panelRoutineId() ?? "");
  return (
    <If
      when={creating()}
      else={
        <If when={open()} else={<RoutineList botId={props.botId} onNew={() => creating.set(true)} />}>
          {(routine) => (
            <Each of={[routine()]} key={(r) => r.id}>
              {(r) => (
                <RoutineEditor
                  botId={props.botId}
                  routine={r()}
                  onBack={() => panelRoutineId.set(null)}
                  onCreated={() => {}}
                  onOpenMessage={props.onOpenMessage}
                />
              )}
            </Each>
          )}
        </If>
      }
    >
      <RoutineEditor
        botId={props.botId}
        onBack={() => creating.set(false)}
        onCreated={(created) => {
          panelRoutineId.set(created.id);
          creating.set(false);
        }}
        onOpenMessage={props.onOpenMessage}
      />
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

/** The panel's content for one bot; `onClose` hides it (or pops the phone's page), `onOpenMessage` opens a message a routine posted. */
export function BotDetails(props: { botId: string; onClose: () => void; onOpenMessage: OpenMessage }) {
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
          <Scroll keyboardShouldPersistTaps="handled" class="flex-1" contentClass="p-4">
            {(() => {
              switch (panelTab()) {
                case "settings":
                  return (
                    <Each of={[bot()]} key={(item) => item.id}>
                      {(item) => <SettingsTab bot={item()} />}
                    </Each>
                  );
                case "routines":
                  return <RoutinesTab botId={props.botId} onOpenMessage={props.onOpenMessage} />;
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
export function BotPage(props: { botId: string; onOpenMessage: OpenMessage }) {
  return <BotDetails botId={props.botId} onClose={closePanel} onOpenMessage={props.onOpenMessage} />;
}
