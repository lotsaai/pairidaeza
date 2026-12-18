import { TextView } from "nsh/base";

/** A Markdown or HTML document in the text colour of the surface it is on; `selectable` where people copy it. */
export function RichText(props: { markdown?: string; html?: string; selectable?: boolean; surface?: "background" | "card" }) {
  return (
    <TextView
      markdown={props.markdown}
      html={props.html}
      selectable={props.selectable}
      class={props.surface === "card" ? "text-card-foreground" : "text-foreground"}
    />
  );
}
