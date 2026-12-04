import { Text } from "nsh";
import { Toggle, ToggleGroup } from "nsh/base";

/** One of a few options side by side, the chosen one raised. `class` places it; with `w-full` the options share the row. */
export function Segmented<V extends string>(props: {
  options: { value: V; label: string }[];
  value: V;
  onChange: (value: V) => void;
  disabled?: boolean;
  class?: string;
}) {
  return (
    <ToggleGroup disabled={props.disabled} class={`flex-row gap-1 rounded-lg bg-muted p-1 ${props.class ?? ""}`}>
      <Each of={props.options} key={(o) => o.value}>
        {(option) => (
          <Toggle
            pressed={props.value === option().value}
            onChange={() => props.onChange(option().value)}
            class="group min-h-8 grow items-center justify-center rounded-md px-3 hover:bg-accent aria-pressed:bg-background aria-pressed:shadow-sm aria-pressed:shadow-shadow-color"
          >
            <Text class="text-sm text-nowrap text-muted-foreground group-aria-pressed:font-medium group-aria-pressed:text-foreground">
              {option().label}
            </Text>
          </Toggle>
        )}
      </Each>
    </ToggleGroup>
  );
}
