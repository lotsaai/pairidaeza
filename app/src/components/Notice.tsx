import { type JSX, Text, View } from "nsh";
import { Icon } from "./Icon";

/** A tinted message box whose icon carries the colour, so the text stays readable (rakazo `Notice`, tones `error` and `success`); `action`
 * sits after the text. */
export function Notice(props: { children: string; class?: string; tone?: "error" | "success"; action?: JSX.Element }) {
  const success = () => props.tone === "success";
  return (
    <View
      role={success() ? "status" : "alert"}
      class={`flex-row flex-wrap items-center gap-2.5 rounded-lg border px-3 py-2.5 ${
        success() ? "border-border bg-muted" : "border-destructive/40 bg-destructive/10"
      } ${props.class ?? ""}`}
    >
      <Icon name={success() ? "check" : "circle-alert"} size={16} tone={success() ? "foreground" : "destructive"} />
      <Text class="min-w-0 shrink text-sm text-foreground">{props.children}</Text>
      {props.action}
    </View>
  );
}
