import { View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "./Icon";

/** The composer's send button: the primary colour, or `color` (a bot's bubble colours, which are data) while it can send. */
export function SendButton(props: { disabled: boolean; onPress: () => void; color?: { background: string; foreground: string } }) {
  const tint = () => (props.disabled ? undefined : props.color);
  return (
    <Button
      accessibilityLabel="Send"
      disabled={props.disabled}
      onPress={props.onPress}
      class={`size-8 items-center justify-center rounded-full disabled:bg-primary-disabled ${props.color ? "" : "bg-primary active:bg-primary/80"}`}
      style={tint() ? { backgroundColor: tint()?.background } : undefined}
    >
      <View class={props.disabled ? "opacity-30" : ""}>
        <Icon name="arrow-up" size={16} tone="primary-foreground" color={tint()?.foreground} />
      </View>
    </Button>
  );
}
