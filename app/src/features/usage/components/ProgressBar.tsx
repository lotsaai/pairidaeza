import { Progress } from "nsh/base";

/** A thin bar showing how much of an allowance is used (0 to 100); rakazo's `Progress` track (`h-1 rounded-full bg-muted`) with the link-colored indicator PlanUsage gives it. */
export function ProgressBar(props: { value: number; label: string }) {
  return (
    <Progress
      value={props.value}
      accessibilityLabel={props.label}
      trackClass="h-1 w-full overflow-hidden rounded-full bg-muted"
      indicatorClass="h-full rounded-full bg-link"
    />
  );
}
