import { Text, View } from "nsh";
import { type CalendarEntry, DatePicker } from "nsh/base";
import { popupClass } from "./AppMenu";
import { Icon } from "./Icon";
import { fieldTriggerClass } from "./SelectField";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEKDAYS = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

/** The calendar draws nothing itself: each item's content, by kind. */
function CalendarItem(entry: CalendarEntry) {
  switch (entry.kind) {
    case "previous":
      return <Icon name="chevron-left" size={16} />;
    case "next":
      return <Icon name="chevron-right" size={16} />;
    case "weekday":
      return <Text class="text-xs text-muted-foreground">{WEEKDAYS[entry.value]}</Text>;
    case "monthToggle":
    case "month":
      return <Text class="text-sm font-medium text-popover-foreground">{MONTHS[entry.month - 1]}</Text>;
    default:
      return (
        <Text class="text-sm text-popover-foreground group-selected:text-primary-foreground group-data-outside:text-muted-foreground">
          {String(entry.value)}
        </Text>
      );
  }
}

/** A day picked from a calendar, kept as an ISO `YYYY-MM-DD` string ("" when unset). `class` places the trigger. */
export function DateField(props: { label: string; value: string; onChange: (value: string) => void; class?: string }) {
  return (
    <DatePicker
      value={props.value || null}
      onChange={({ value }) => props.onChange(typeof value === "string" ? value : "")}
      accessibilityLabel={props.label}
      popupClass={`${popupClass} w-64 p-0`}
      calendarClass="gap-2 p-2"
      headerClass="flex-row items-center justify-between"
      rowClass="flex-row"
      itemClass="group h-8 min-w-8 items-center justify-center rounded-md px-1 hover:bg-accent selected:bg-primary data-today:border data-today:border-border disabled:opacity-40"
      renderItem={CalendarItem}
      previousAccessibilityLabel="Previous month"
      nextAccessibilityLabel="Next month"
      trigger={
        <View class={`${fieldTriggerClass} ${props.class ?? ""}`}>
          <Text class={`text-sm ${props.value ? "text-foreground" : "text-muted-foreground"}`}>{props.value || "Pick a date"}</Text>
          <Icon name="calendar" size={14} tone="muted-foreground" />
        </View>
      }
    />
  );
}
