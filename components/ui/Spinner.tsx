import { reduceMotion, type Tokens, View } from "nsh";
import { Icon } from "./Icon";

/** A turning ring beside a control whose operation is running. With reduced motion it holds still; the busy label still says so. */
export function Spinner(props: { size?: number; tone?: keyof Tokens }) {
  return (
    <View
      style={{
        animationName: reduceMotion() ? "none" : "spin",
        animationDuration: 800,
        animationTimingFunction: "linear",
        animationIterationCount: "infinite",
        animationFrameRate: 30,
      }}
    >
      <Icon name="loader-circle" size={props.size ?? 16} tone={props.tone ?? "muted-foreground"} />
    </View>
  );
}
