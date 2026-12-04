import { split } from "nsh";
import { Popover as BasePopover, type PopoverProps } from "nsh/base";
import { popupClass } from "./AppMenu";

/** Content beside its trigger on the app's popup surface; `flush` content draws its own edges. `popupClass` sizes it (width). */
export function Popover(props: PopoverProps & { flush?: boolean }) {
  const [own, rest] = split(props, ["flush", "popupClass"]);
  return (
    <BasePopover offset={4} {...rest} popupClass={`${popupClass} ${own.flush ? "overflow-hidden p-0" : ""} ${own.popupClass ?? ""}`} />
  );
}
