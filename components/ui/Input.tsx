import { split } from "nsh";
import { Input as BaseInput, type InputProps } from "nsh/base";

const field = "min-h-10 rounded-(--radius) border border-input px-3 text-foreground placeholder:text-muted-foreground";

const variants = {
  /** A form field. */
  field,
  /** A form field in a toolbar or list header. */
  compact: `${field} min-h-9 text-sm`,
  /** The search box heading a page of results. */
  search: `${field} min-h-11 rounded-xl px-4`,
  /** Source text: a monospaced form field. */
  code: `${field} font-mono text-sm`,
  /** A label edited in place: a field only under the pointer. */
  inline: `${field} border-transparent bg-transparent px-2 hover:bg-accent/60`,
  /** Text typed into a surface that draws its own box (the composer). */
  bare: "min-h-8 py-1 text-foreground placeholder:text-muted-foreground",
  /** The search line at the top of a popup: plain text in the popup's colors. */
  menu: "text-popover-foreground placeholder:text-muted-foreground",
} as const;

/** A text field in one of the app's variants; `multiline` ones pad their lines. `class` places it (width, height, flex). */
export function Input(props: InputProps & { variant?: keyof typeof variants }) {
  const [own, rest] = split(props, ["variant", "class"]);
  return (
    <BaseInput
      {...rest}
      class={`${variants[own.variant ?? "field"]} ${props.multiline && own.variant !== "bare" ? "py-2" : ""} ${own.class ?? ""}`}
    />
  );
}
