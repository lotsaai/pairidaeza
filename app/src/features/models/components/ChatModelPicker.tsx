import { type JSX, signal, Text, type ViewRef, View } from "nsh";
import { Button } from "nsh/base";
import { CommandMenu } from "../../../components/CommandMenu";
import { Icon } from "../../../components/Icon";
import { Popover } from "../../../components/Popover";
import { Tooltip } from "../../../components/Tooltip";
import { type ChatModelChoice, collapseOlderModels, groupModelChoices, modelChoiceSearchText } from "../bot-model";
import { type ModelMark, modelMark } from "../model-marks";
import { SEARCH_THRESHOLD } from "../state";
import { ModelMarkIcon } from "./ModelMarkIcon";

const MORE = "more:";
const CONNECT = "connect-a-model";

/** That a model reads no images, beside its name. */
function TextOnlyMark() {
  return (
    <View accessibilityLabel="Can't read images" tooltip={<Tooltip label="Can't read images" />} class="shrink-0">
      <Icon name="image-off" size={14} tone="muted-foreground" />
    </View>
  );
}

/**
 * A bot's model as one settings row, or as a small button in the message box (`compact`): either names the model in use and opens the
 * list, sectioned by the connection that runs each model, newest first, with older versions behind Show more.
 */
export function ChatModelPicker(props: {
  testID?: string;
  choices: readonly ChatModelChoice[];
  value: string;
  onChange: (key: string) => void;
  compact?: boolean;
  /** What the button calls the selected choice, when that differs from its row in the list. */
  selectedLabel?: string;
  /** Shown after the model on the compact button, such as its thinking level. */
  detail?: string;
  /** More of the model's settings beside the list (`compact` only); `close` shuts the panel. */
  aside?: (close: () => void) => JSX.Element;
  /** The selected model's maker, marked on the compact button. */
  mark?: ModelMark;
  /** Whether picking this model leaves the panel open, so its other settings can be changed next. */
  staysOpen?: (key: string) => boolean;
  /** Offered at the end of the list, to connect a provider's models. */
  onConnect?: () => void;
  disabled?: boolean;
  /** Controls whether the list is open, for a caller that also opens it from the keyboard. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Shown on hover over the compact button, such as its keyboard shortcuts. */
  hint?: string;
  /** The row's button, for a caller that moves the focus to it. */
  buttonRef?: (node: ViewRef) => void;
}) {
  const openState = signal(false);
  const open = () => props.open ?? openState();
  const query = signal("");
  // Older versions of each model wait behind Show more, one provider at a time.
  const expanded = signal<ReadonlySet<string>>(new Set());
  const anchorWidth = signal(0);
  const needle = () => query().trim().toLowerCase();
  const visible = () =>
    needle() === ""
      ? props.choices
      : props.choices.filter((choice) => modelChoiceSearchText(choice).some((part) => part.toLowerCase().includes(needle())));
  const showSearch = () => props.choices.length > SEARCH_THRESHOLD || needle() !== "";
  const sections = () => collapseOlderModels(groupModelChoices(visible()), props.value, expanded());
  const selected = () => props.choices.find((choice) => choice.key === props.value);
  const textOnly = () => selected()?.images === false;
  const model = () => props.selectedLabel ?? selected()?.label ?? "Choose a model";
  const rows = () => new Map(sections().flatMap((section) => section.data.map((choice) => [choice.key, choice] as const)));
  // A provider section's heading carries its maker's mark when all its models share one.
  const headingMarks = () =>
    new Map(
      sections().flatMap((section) => {
        const first = section.data[0] ? modelMark(section.data[0]) : undefined;
        const shared = first && section.data.every((model) => modelMark(model) === first) ? first : undefined;
        return section.heading ? [[section.heading, shared] as const] : [];
      }),
    );
  const items = () => [
    ...sections().flatMap((section) => [
      ...section.data.map((choice) => ({
        id: choice.key,
        label: choice.label,
        group: section.heading ?? null,
        checked: choice.key === props.value,
      })),
      ...(section.collapsed ? [{ id: `${MORE}${section.key}`, label: "Show more", group: section.heading ?? null }] : []),
    ]),
    ...(props.onConnect ? [{ id: CONNECT, label: "Connect a model", group: null }] : []),
  ];
  const openChange = (next: boolean) => {
    // A list closed by its owner (a keyboard shortcut) starts unfiltered next time too.
    if (!next) {
      query.set("");
      expanded.set(new Set());
    }
    openState.set(next);
    props.onOpenChange?.(next);
  };
  const choose = (id: string) => {
    if (id.startsWith(MORE)) return expanded.set(new Set([...expanded(), id.slice(MORE.length)]));
    if (id === CONNECT) {
      openChange(false);
      return props.onConnect?.();
    }
    props.onChange(id);
    if (!props.staysOpen?.(id)) openChange(false);
  };
  const aside = () => (props.compact && open() ? props.aside?.(() => openChange(false)) : undefined);
  const trigger = () =>
    props.compact ? (
      <Button
        testID={props.testID}
        disabled={props.disabled}
        accessibilityLabel={props.detail ? `Model: ${model()}, ${props.detail}` : `Model: ${model()}`}
        tooltip={props.hint && !open() ? <Tooltip label={props.hint} /> : undefined}
        class="h-8 min-w-0 max-w-64 flex-row items-center gap-1.5 rounded-full px-2.5 hover:bg-accent disabled:opacity-40"
      >
        <ModelMarkIcon mark={props.mark} size={14} />
        <Text class="min-w-0 shrink truncate text-sm text-foreground">{model()}</Text>
        <If when={props.detail}>{(detail) => <Text class="shrink-0 text-sm text-muted-foreground">{detail()}</Text>}</If>
        <If when={textOnly()}>
          <TextOnlyMark />
        </If>
        <Icon name="chevron-down" size={14} tone="muted-foreground" />
      </Button>
    ) : (
      <Button
        testID={props.testID}
        ref={(node: ViewRef) => props.buttonRef?.(node)}
        disabled={props.disabled}
        accessibilityLabel={`Model: ${model()}`}
        onLayout={({ bounds }) => anchorWidth.set(bounds.size.width)}
        class="min-h-12 w-full flex-row items-center justify-between gap-3 disabled:opacity-60"
      >
        <Text class="shrink-0 text-base text-foreground">Model</Text>
        <View class="min-w-0 shrink flex-row items-center gap-2">
          <Text class="min-w-0 shrink truncate text-base text-muted-foreground">{model()}</Text>
          <If when={textOnly()}>
            <TextOnlyMark />
          </If>
          <Icon name="chevron-right" size={16} tone="muted-foreground" />
        </View>
      </Button>
    );
  return (
    <Popover
      open={open()}
      onOpenChange={({ open: next }) => openChange(next)}
      placement={props.compact ? "top" : "bottom"}
      align={props.compact ? "end" : "start"}
      flush
      popupClass={props.compact ? (aside() ? "w-[40rem] max-w-full flex-row" : "w-80 max-w-full") : "max-w-full"}
      popupStyle={props.compact || anchorWidth() === 0 ? undefined : { width: anchorWidth() }}
      trigger={trigger()}
    >
      <View class={aside() ? "min-w-0 flex-1" : ""}>
        <CommandMenu
          items={items()}
          query={query()}
          onQueryChange={({ query: next }) => query.set(next)}
          filterable={false}
          searchable={showSearch()}
          autoFocus
          placeholder="Search"
          accessibilityLabel="Model options"
          searchAccessibilityLabel="Search models"
          onSelect={({ id }) => choose(id)}
          onCancel={() => openChange(false)}
          renderGroup={(group) => (
            <View class="flex-row items-center gap-1.5 px-2 pb-1 pt-2">
              <If when={headingMarks().get(group.heading)}>{(mark) => <ModelMarkIcon mark={mark()} size={12} />}</If>
              <Text class="text-xs font-medium text-muted-foreground">{group.heading}</Text>
            </View>
          )}
          renderItem={(entry) => (
            <View class="flex-row items-center gap-2">
              <If when={entry.id === CONNECT}>
                <Icon name="plus" size={16} tone="popover-foreground" />
              </If>
              <Text
                class={`min-w-0 flex-1 shrink truncate text-sm ${entry.id.startsWith(MORE) ? "text-muted-foreground" : "text-popover-foreground"}`}
              >
                {rows().get(entry.id)?.title ?? entry.label}
              </Text>
              <If when={rows().get(entry.id)?.images === false}>
                <TextOnlyMark />
              </If>
              <If when={entry.checked}>
                <Icon name="check" size={16} tone="popover-foreground" />
              </If>
            </View>
          )}
          emptyLabel="No matching models"
        />
      </View>
      <If when={aside()}>{(panel) => <View class="w-52 shrink-0 border-s border-border">{panel()}</View>}</If>
    </Popover>
  );
}
