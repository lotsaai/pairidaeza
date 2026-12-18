import type { JSX } from "nsh";
import { Checkbox as BaseCheckbox } from "nsh/base";
import { Icon } from "./Icon";

const looks = {
  /** The box beside its label. */
  plain: "",
  /** `plain`, a pointer target tall. */
  compact: "min-h-8",
  /** A padded row. */
  row: "min-h-9 rounded-(--radius) px-1",
  /** A row of a list, a touch target tall, washed under the pointer. */
  listRow: "min-h-11 rounded-(--radius) px-2 py-1.5 hover:bg-accent",
} as const;

const sizes = {
  sm: { box: "size-4", mark: 12 },
  md: { box: "size-5", mark: 14 },
} as const;

/**
 * A checkbox; `children` is its visible label, which presses it too. `indeterminate` shows a partial selection.
 * `class` places it and lays out the box and the label (flex, gap, margin).
 */
export function Checkbox(props: {
  label: string;
  checked: boolean;
  indeterminate?: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  variant?: keyof typeof looks;
  size?: keyof typeof sizes;
  testID?: string;
  class?: string;
  children?: JSX.Element;
}) {
  const size = () => sizes[props.size ?? "md"];
  const marked = () => props.checked || props.indeterminate;
  // Dimmed, the primary fill and its mark fall under 3:1 against the page and each other; a neutral fill keeps the mark legible.
  const box = () =>
    props.disabled
      ? marked()
        ? "border-foreground bg-foreground"
        : "border-input"
      : "border-input checked:border-primary checked:bg-primary indeterminate:border-primary indeterminate:bg-primary";
  return (
    <BaseCheckbox
      checked={props.checked}
      indeterminate={props.indeterminate}
      disabled={props.disabled}
      onChange={({ checked }) => props.onChange(checked)}
      accessibilityLabel={props.label}
      testID={props.testID}
      class={`${looks[props.variant ?? "plain"]} disabled:opacity-60 ${props.class ?? ""}`}
      indicatorClass={`${size().box} items-center justify-center rounded-sm border ${box()}`}
      indicator={
        <If when={marked()}>
          <Icon
            name={props.indeterminate ? "minus" : "check"}
            size={size().mark}
            tone={props.disabled ? "background" : "primary-foreground"}
          />
        </If>
      }
    >
      {props.children}
    </BaseCheckbox>
  );
}
