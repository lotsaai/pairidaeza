import { split, Text, View } from "nsh";
import { Dialog, type DialogProps } from "nsh/base";
import { menuBackdrop } from "./AppMenu";
import { IconButton } from "./IconButton";

const sizes = {
  sm: "max-w-sm",
  md: "max-w-md",
  lg: "max-w-xl",
  xl: "max-w-2xl",
  /** A full overlay: a fixed panel whose children lay out and scroll their own panes. */
  "2xl": "my-auto h-[760px] max-h-[95%] max-w-[1080px] rounded-2xl",
} as const;

/**
 * A dialog over the window: a card of `size` (padded, or `flush` for content that lays out its own edges), or a
 * full-screen page (`size="full"`). With `title` and `onDismiss` it heads itself with the title and a close button.
 * `class` places the card (margin, height, gap).
 */
export function Modal(
  props: DialogProps & {
    size: keyof typeof sizes | "full";
    flush?: boolean;
    title?: string;
    /** What screen readers call the close button. */
    dismissLabel?: string;
    onDismiss?: () => void;
  },
) {
  const [own, rest] = split(props, ["size", "flush", "class", "title", "dismissLabel", "onDismiss", "children"]);
  const full = () => own.size === "full";
  return (
    <Dialog
      animation="fade"
      {...rest}
      presentation={full() ? "fullScreen" : undefined}
      backdropClass={full() ? undefined : menuBackdrop}
      class={
        full()
          ? "flex-1 bg-background"
          : `mt-24 w-full self-center rounded-(--radius) border border-border bg-popover shadow-lg shadow-shadow-color ${sizes[own.size as keyof typeof sizes]} ${own.flush ? "overflow-hidden" : "p-5"} ${own.class ?? ""}`
      }
    >
      <If when={own.title}>
        {(title) => (
          <View class={`flex-row items-start justify-between gap-2 ${own.flush ? "px-5 pt-5" : ""}`}>
            <Text role="header" class="flex-1 text-lg font-semibold text-popover-foreground">
              {title()}
            </Text>
            <If when={own.onDismiss}>{(dismiss) => <IconButton icon="x" label={own.dismissLabel ?? "Close"} onPress={dismiss()} />}</If>
          </View>
        )}
      </If>
      {own.children}
    </Dialog>
  );
}
