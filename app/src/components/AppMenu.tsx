import type { JSX } from "nsh";
import { Menu } from "nsh/base";

/** The popup surface menus, popovers and sheets share. */
export const popupClass = "min-w-48 rounded-(--radius) border border-border bg-popover p-1 shadow-lg shadow-shadow-color";

/** The backdrop behind a menu shown as a sheet on phones. */
export const menuBackdrop = "bg-overlay";

/** A menu opened by `trigger`: a popup on desktops, a sheet on phones, in the app's popup surface. */
export function AppMenu(props: {
  trigger: JSX.Element;
  children: JSX.Element;
  align?: "start" | "center" | "end";
  onOpenChange?: (open: boolean) => void;
}) {
  return (
    <Menu
      trigger={props.trigger}
      align={props.align}
      offset={4}
      popupClass={popupClass}
      backdropClass={menuBackdrop}
      onOpenChange={props.onOpenChange && (({ open }) => props.onOpenChange?.(open))}
    >
      {props.children}
    </Menu>
  );
}
