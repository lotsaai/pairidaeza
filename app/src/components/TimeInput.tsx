import { TimeField } from "nsh/base";
import { fieldTriggerClass } from "./SelectField";

export function TimeInput(props: { label: string; value: string; onChange: (value: string) => void; class?: string }) {
  return (
    <TimeField
      value={props.value}
      onChange={({ value }) => props.onChange(value)}
      accessibilityLabel={props.label}
      class={`${fieldTriggerClass} w-24 justify-start gap-0 ${props.class ?? ""}`}
      segmentClass="rounded-sm px-0.5 text-sm tabular-nums text-foreground focus:bg-accent focus:text-accent-foreground"
      separatorClass="text-sm text-muted-foreground"
    />
  );
}
