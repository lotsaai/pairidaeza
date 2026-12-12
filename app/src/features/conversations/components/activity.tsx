// Activity: what the bots are doing, from the space's runs on the server, in sections. On desktops and the web it narrows by search,
// status and dates; a phone lists only the chats of its inbox, with their row actions, and has no search or filters.
import { computed, type JSX, locale, Scroll, Text, View } from "nsh";
import { Button } from "nsh/base";
import { AppContextMenu } from "../../../components/AppContextMenu";
import { DateField } from "../../../components/DateField";
import { Field } from "../../../components/Field";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { SelectField } from "../../../components/SelectField";
import { Spinner } from "../../../components/Spinner";
import { TextButton } from "../../../components/TextButton";
import { BotFace, botById } from "../../bots";
import { wide } from "../../shell";
import { activeRuns, readRunsAgain, recentRuns, runsRead } from "../activity-state";
import { ChatActions } from "../pages/chatActions";
import { botsOfChat, type Chat, chatById, listedChats, type RunActivity, type RunState } from "../state";
import { ChatAvatar } from "./ChatAvatar";
import {
  activitySections,
  activityTime,
  appliedFilters,
  clearFilter,
  emptyFilters,
  filterCount,
  filtersSet,
  runMatches,
  searchText,
  STATUS_FILTERS,
  STATUS_LABEL,
} from "../sidebar-logic";
import { activityFilters, filtersExpanded, isOpen, openSpaceChat, toggle } from "../sidebar";

const applied = () => appliedFilters(activityFilters());
/** How many filters apply, the search included: the search field stays out while any does. */
export const appliedFilterCount = () => filterCount(applied());

const STATUS_TONE: Record<RunState, string> = {
  queued: "text-foreground",
  leased: "text-foreground",
  running: "text-foreground",
  waitingInput: "text-warning",
  waitingTakeover: "text-warning",
  completed: "text-success",
  failed: "text-destructive",
  cancelled: "text-muted-foreground",
};

/** The runs in their sections, narrowed by the filters on desktops and the web; a phone lists only the chats of its inbox. */
function readActivity() {
  const phone = !wide();
  const f = applied();
  const on = !phone && filterCount(f) > 0;
  const keep = (run: RunActivity) => !on || runMatches(run, searchText(run, run.promptSnippet), f);
  const active = activeRuns().filter(keep);
  const recent = recentRuns().filter(keep);
  const chats: readonly Chat[] = listedChats();
  const sections = activitySections({ active, recent, chats, now: Date.now() });
  return {
    ...sections,
    unread: on ? [] : sections.unread,
    recent: on ? sections.settled : sections.recent,
    on,
    anyRuns: activeRuns().length + recentRuns().length > 0,
  };
}

function Header(props: { groupKey: string; label: string; count: number; defaultOpen: boolean }) {
  const open = () => isOpen(props.groupKey, props.defaultOpen);
  return (
    <View
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ expanded: open() }}
      onPress={() => toggle(props.groupKey)}
      class="flex-row items-center gap-1.5 rounded-(--radius) px-3 pt-3 pb-1 hover:bg-sidebar-accent/60"
    >
      <Text role="header" class="flex-1 truncate text-xs font-medium text-muted-foreground">
        {props.label}
      </Text>
      <Text class="text-xs text-muted-foreground tabular-nums">{String(props.count)}</Text>
      <Icon name={open() ? "chevron-down" : "chevron-right"} size={14} tone="muted-foreground" />
    </View>
  );
}

function Section(props: { name: string; label: string; count: number; defaultOpen: boolean; children: JSX.Element }) {
  const key = `activity:${props.name}`;
  return (
    <If when={props.count > 0}>
      <Header groupKey={key} label={props.label} count={props.count} defaultOpen={props.defaultOpen} />
      <If when={isOpen(key, props.defaultOpen)}>{props.children}</If>
    </If>
  );
}

/** A chat's row, with its inbox actions on a phone (a long press). */
function Actions(props: { chatId: string; children: JSX.Element }) {
  return (
    <If when={!wide()} else={props.children}>
      <AppContextMenu trigger={props.children}>
        <ChatActions chatId={props.chatId} />
      </AppContextMenu>
    </If>
  );
}

/** One run: its bot (turning while it works), the group, what it was asked; a detailed row says how and when it ended. */
function RunRow(props: { run: RunActivity; detailed: boolean }) {
  const bot = () => botById(props.run.botId);
  const status = () => STATUS_LABEL[props.run.status];
  const working = () => props.run.status === "queued" || props.run.status === "leased" || props.run.status === "running";
  const title = () => [props.run.botName, props.run.groupName].filter(Boolean).join(", ");
  // A phone's detailed row puts the status in the preview, as its inbox rows do.
  const preview = () =>
    props.detailed && !wide() ? (props.run.promptSnippet ? `${status()}: ${props.run.promptSnippet}` : status()) : props.run.promptSnippet;
  return (
    <Actions chatId={props.run.threadId}>
      <Button
        accessibilityLabel={`${title()}, ${status()}`}
        onPress={() => openSpaceChat(props.run.threadId)}
        class="flex-row items-center gap-3 rounded-(--radius) px-3 py-2 hover:bg-sidebar-accent/60 active:bg-sidebar-accent"
      >
        <BotFace bot={bot() ?? { name: props.run.botName, color: "" }} size={28} working={working()} />
        <View class="min-w-0 flex-1 gap-0.5">
          <View class="flex-row items-center gap-2">
            <Text class="shrink truncate font-medium text-sidebar-foreground">{props.run.botName}</Text>
            <If when={props.run.groupName}>{(group) => <Text class="min-w-0 flex-1 truncate text-muted-foreground">{group()}</Text>}</If>
            <View class="flex-1" />
            <If when={props.detailed}>
              <Text class="text-xs text-muted-foreground">{activityTime(props.run.updatedAt, locale())}</Text>
            </If>
          </View>
          <View class="flex-row items-center gap-2">
            <Text class="flex-1 truncate text-sm text-muted-foreground">{preview()}</Text>
            <If when={props.detailed && wide()}>
              <Text class={`text-xs ${STATUS_TONE[props.run.status]}`}>{status()}</Text>
            </If>
          </View>
        </View>
      </Button>
    </Actions>
  );
}

function UnreadRow(props: { chatId: string }) {
  const chat = () => chatById(props.chatId);
  return (
    <Actions chatId={props.chatId}>
      <Button
        accessibilityLabel={chat()?.title}
        onPress={() => openSpaceChat(props.chatId)}
        class="flex-row items-center gap-3 rounded-(--radius) px-3 py-2 hover:bg-sidebar-accent/60 active:bg-sidebar-accent"
      >
        <ChatAvatar bots={botsOfChat(props.chatId)} size={28} />
        <View class="min-w-0 flex-1 gap-0.5">
          <Text class="truncate font-medium text-sidebar-foreground">{chat()?.title}</Text>
          <Text class="truncate text-sm text-muted-foreground">{chat()?.preview}</Text>
        </View>
      </Button>
    </Actions>
  );
}

/** The search field's filter toggle; a dot says a status or a date applies. */
export function FilterToggle() {
  return (
    <View>
      <IconButton
        icon="sliders-horizontal"
        label="Filters"
        selected={filtersExpanded()}
        onPress={() => filtersExpanded.update((v) => !v)}
      />
      <If when={filtersSet(applied())}>
        <View class="absolute top-1.5 right-1.5 size-1.5 rounded-full bg-primary" accessibilityLabel="Filters apply" />
      </If>
    </View>
  );
}

const statusItems = [{ value: "all", title: "All statuses" }, ...STATUS_FILTERS.map((s) => ({ value: s, title: STATUS_LABEL[s] }))];

function FilterFields() {
  const filters = activityFilters;
  return (
    <View class="gap-2 px-3 pb-2">
      <Field label="Status">
        <SelectField
          label="Status"
          class="w-full"
          items={statusItems}
          value={filters().status}
          onChange={(value) => filters.update((f) => ({ ...f, status: value as typeof f.status }))}
        />
      </Field>
      <View class="flex-row gap-2">
        <View class="min-w-0 flex-1">
          <Field label="From">
            <DateField label="From" class="w-full" value={filters().from} onChange={(from) => filters.update((f) => ({ ...f, from }))} />
          </Field>
        </View>
        <View class="min-w-0 flex-1">
          <Field label="To">
            <DateField label="To" class="w-full" value={filters().to} onChange={(to) => filters.update((f) => ({ ...f, to }))} />
          </Field>
        </View>
      </View>
    </View>
  );
}

function Chip(props: { label: string; onClear: () => void }) {
  return (
    <Button
      accessibilityLabel={`Clear filter ${props.label}`}
      onPress={props.onClear}
      class="flex-row items-center gap-1 rounded-full border border-border bg-muted px-2 py-0.5 hover:bg-accent active:bg-accent"
    >
      <Text class="text-xs text-foreground">{props.label}</Text>
      <Icon name="x" size={12} tone="muted-foreground" />
    </Button>
  );
}

function FilterChips() {
  const f = applied;
  const clear = (field: Parameters<typeof clearFilter>[1]) => activityFilters.update((cur) => clearFilter(cur, field));
  return (
    <If when={appliedFilterCount() > 0}>
      <View class="flex-row flex-wrap items-center gap-1.5 px-3 pb-2">
        <If when={f().query}>
          <Chip label={`Search: ${f().query}`} onClear={() => clear("query")} />
        </If>
        <If when={f().status !== "all"}>
          <Chip label={STATUS_LABEL[f().status as RunState]} onClear={() => clear("status")} />
        </If>
        <If when={f().from}>
          <Chip label={`From ${f().from}`} onClear={() => clear("from")} />
        </If>
        <If when={f().to}>
          <Chip label={`To ${f().to}`} onClear={() => clear("to")} />
        </If>
        <TextButton label="Reset all" variant="ghost" onPress={() => activityFilters.set(emptyFilters())} />
      </View>
    </If>
  );
}

export function ActivityList() {
  const activity = computed(readActivity);
  const shown = () => activity().attention.length + activity().working.length + activity().unread.length + activity().recent.length;
  return (
    <Scroll class="flex-1" contentClass="px-2 pb-2">
      <If when={filtersExpanded() && wide()}>
        <FilterFields />
      </If>
      <If when={wide()}>
        <FilterChips />
      </If>
      <If when={runsRead() === "failed"}>
        <View class="items-start gap-1 px-3 py-2">
          <Text role="alert" class="text-sm text-destructive">
            Could not load activity
          </Text>
          <TextButton label="Try again" variant="ghost" onPress={readRunsAgain} />
        </View>
      </If>
      <If when={runsRead() === "loading" && shown() === 0}>
        <View class="items-center px-3 py-4" accessibilityLabel="Loading activity…">
          <If when={wide()}>
            <Spinner />
          </If>
        </View>
      </If>
      <If when={runsRead() === "ready" && shown() === 0}>
        <Text class="px-3 py-2 text-sm text-muted-foreground">
          {activity().on && activity().anyRuns ? "No runs match these filters." : "No runs yet"}
        </Text>
      </If>
      <Section name="attention" label="Needs attention" count={activity().attention.length} defaultOpen>
        <Each of={activity().attention} key={(r) => r.runId}>
          {(run) => <RunRow run={run()} detailed={false} />}
        </Each>
      </Section>
      <Section name="working" label="Working" count={activity().working.length} defaultOpen={false}>
        <Each of={activity().working} key={(r) => r.runId}>
          {(run) => <RunRow run={run()} detailed={false} />}
        </Each>
      </Section>
      <Section name="unread" label="Unread" count={activity().unread.length} defaultOpen={false}>
        <Each of={activity().unread} key={(c) => c.id}>
          {(chat) => <UnreadRow chatId={chat().id} />}
        </Each>
      </Section>
      <Section name="recent" label="Recent" count={activity().recent.length} defaultOpen>
        <Each of={activity().recent} key={(r) => r.runId}>
          {(run) => <RunRow run={run()} detailed />}
        </Each>
      </Section>
    </Scroll>
  );
}
