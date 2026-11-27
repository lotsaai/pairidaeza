import { Text } from "nsh";
import { Tooltip as BaseTooltip, type TooltipProps } from "nsh/base";

/** A short label shown by a view's `tooltip` while the pointer rests on it or it holds the focus. */
export function Tooltip(props: { label: string; placement?: TooltipProps["placement"] }) {
  return (
    <BaseTooltip placement={props.placement} class="max-w-xs rounded-md bg-foreground px-3 py-1.5">
      <Text class="text-xs text-background">{props.label}</Text>
    </BaseTooltip>
  );
}
