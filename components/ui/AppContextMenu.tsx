import type { JSX } from "nsh";
import { ContextMenu } from "nsh/base";
import { menuBackdrop, popupClass } from "./AppMenu";

/** A menu opened by a right click on desktops or a held finger on phones. */
export function AppContextMenu(props: { trigger: JSX.Element; children: JSX.Element }) {
  return (
    <ContextMenu trigger={props.trigger} popupClass={popupClass} backdropClass={menuBackdrop}>
      {props.children}
    </ContextMenu>
  );
}
