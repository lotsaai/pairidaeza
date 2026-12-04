import { Text } from "nsh";
import { Button } from "nsh/base";

const chipVariants = {
  /** The chosen one filled with the primary color. */
  filled: { box: "bg-secondary selected:bg-primary", label: "text-foreground group-selected:text-primary-foreground" },
  /** The chosen one on the accent wash, the others muted. */
  ghost: { box: "hover:bg-accent selected:bg-accent", label: "text-muted-foreground group-selected:text-foreground" },
} as const;

/** One filter of a row of them; `count` follows the label with how many items it holds. */
export function FilterChip(props: {
  label: string;
  selected: boolean;
  onPress: () => void;
  count?: number;
  variant?: keyof typeof chipVariants;
  testID?: string;
}) {
  const variant = () => chipVariants[props.variant ?? "filled"];
  return (
    <Button
      selected={props.selected}
      testID={props.testID}
      accessibilityLabel={props.count === undefined ? props.label : `${props.label} ${props.count}`}
      onPress={props.onPress}
      class={`group min-h-8 flex-row items-center justify-center gap-1.5 rounded-full px-3.5 ${variant().box}`}
    >
      <Text class={`text-sm ${variant().label}`}>{props.label}</Text>
      <If when={props.count !== undefined}>
        <Text class="text-sm tabular-nums text-muted-foreground">{String(props.count)}</Text>
      </If>
    </Button>
  );
}
