import { platform, split } from "nsh";
import { Button, type ButtonProps } from "nsh/base";

/** Each look: shape, size, padding, colours and state styles. Layout (flex, gap, width, alignment, margin) is the caller's `class`. */
const looks = {
  /** No look: the content draws itself. */
  plain: "",
  /** Text only; its label brightens with `group-hover:`. */
  text: "group",
  /** A small text action under content. */
  caption: "rounded-md py-0.5",

  /** A row of a bordered list that opens a page. */
  listRow: "min-h-15 px-4 py-3 hover:bg-accent active:bg-accent",
  /** A row of a bordered list that the keyboard highlights. */
  focusRow: "min-h-14 px-4 py-3 hover:bg-accent focus:bg-accent disabled:opacity-50",
  /** `focusRow`, dense. */
  denseFocusRow: "px-3.5 py-2.5 hover:bg-accent focus:bg-accent",
  /** A row of a settings list, on a lighter wash. */
  settingsRow: "min-h-[52px] py-2 ps-3 pe-3 hover:bg-accent/50 disabled:opacity-40",
  /** A row that shows its details under it. */
  expandRow: "px-4 py-3 hover:bg-accent/60",
  /** The "Add …" row ending a list; its label brightens with `group-hover:`. */
  addRow: "group px-3 py-3 disabled:opacity-40",
  /** A row of a card list. */
  cardRow: "px-4 py-3 hover:bg-accent/40 active:bg-accent/40",

  /** A section of the settings sidebar, `selected` while shown; its label follows with `group-hover:` and `group-selected:`. */
  navItem: "group rounded-lg px-2.5 py-2 hover:bg-accent selected:bg-accent disabled:opacity-50",
  /** A link to a page in a panel. */
  navLink: "min-h-11 rounded-lg px-3 hover:bg-accent",
  /** An item of a panel list. */
  item: "rounded-(--radius) px-2.5 py-2 hover:bg-accent active:bg-accent",
  /** `item`, a touch target tall. */
  tallItem: "min-h-11 rounded-(--radius) px-2.5 py-2 hover:bg-accent active:bg-accent disabled:opacity-40",
  /** One choice of a list, `selected` while chosen. */
  option: "rounded-(--radius) px-2 py-2 hover:bg-accent active:bg-accent selected:bg-accent",
  /** A row of the sidebar. */
  sidebarRow: "rounded-(--radius) px-3 py-2 hover:bg-sidebar-accent/60 active:bg-sidebar-accent",
  /** A chat on a sidebar shelf: the row around it draws the hover. */
  shelfRow: "rounded-(--radius) px-3 py-1.5",
  /** A row of a picker popup that the keyboard highlights. */
  pickerRow: "group min-h-11 rounded-md px-2.5 py-1.5 text-sm text-popover-foreground active:bg-accent focus:bg-accent",
  /** A choice in a small popup. */
  popupOption: "min-h-8 rounded-md px-2 hover:bg-accent disabled:opacity-40",
  /** A form row showing the value it opens a picker for. */
  fieldRow: "min-h-12 disabled:opacity-60",

  /** A card on the card surface. */
  card: "min-h-40 rounded-2xl border border-border bg-card p-4 hover:bg-accent/40 active:bg-accent/40",
  /** A dashed tile that makes a new item. */
  newTile: "rounded-(--radius) border border-dashed border-border p-3 hover:bg-accent",
  /** A choice card, filled with the foreground while `selected`; its content inverts with `group-selected:`. */
  choiceCard: "group rounded-xl border border-border px-3.5 py-3 hover:bg-muted/60 selected:border-foreground selected:bg-foreground",
  /** A colour swatch, ringed while `selected`. */
  swatch: "size-8 rounded-full border-2 border-transparent selected:border-foreground",

  /** A chip trigger in a header or toolbar. */
  chip: "h-8 rounded-full px-2.5 hover:bg-accent disabled:opacity-40",
  /** A pill trigger with a summary. */
  pill: "min-h-9 rounded-full px-2.5 hover:bg-accent",
  /** `pill`, tight around avatars. */
  tightPill: "min-h-8 rounded-full px-1.5 hover:bg-accent disabled:opacity-40",
  /** A way back: a chevron, then a label. */
  back: "rounded-full py-1 pe-3 hover:bg-accent",
  /** A small trigger inside a row. */
  smallTrigger: "min-h-7 rounded-md px-2 hover:bg-accent",
  /** A trigger with no wash: its text is the control. */
  inlineTrigger: "rounded-md py-1 disabled:opacity-40",
  /** A small filled tag that opens a menu. */
  tag: "h-6 rounded-full bg-secondary px-2 hover:bg-accent",
  /** A bordered tag that clears a filter. */
  filterTag: "rounded-full border border-border bg-muted px-2 py-0.5 hover:bg-accent active:bg-accent",
  /** A pill on the sidebar's surface. */
  sidebarPill: "min-h-9 rounded-full border border-border bg-sidebar-accent px-4 hover:bg-sidebar-accent/70 active:bg-sidebar-accent/70",
  /** A chip on the card surface heading a chat: an avatar, then a title. */
  headerChip: "rounded-full bg-card py-1 ps-1 pe-3.5 hover:bg-accent active:bg-accent",

  /** A small round icon button. */
  icon: "size-7 rounded-full hover:bg-accent active:bg-accent",
  /** A round tool on the muted surface. */
  tool: "size-8 rounded-full border border-border bg-muted hover:bg-accent active:bg-accent",
  /** `tool`, raised. */
  raisedTool: "size-8 rounded-full border border-border bg-muted shadow-sm hover:bg-accent active:bg-accent",
  /** `tool` at touch size, on the accent while `selected` (its menu open) or disabled (busy). */
  touchTool: "size-11 rounded-full border border-border bg-muted hover:bg-accent active:bg-accent selected:bg-accent disabled:bg-accent",
  /** An emoji to pick. */
  emoji: "size-11 rounded-xl hover:bg-accent",
  /** An action on a message: a pointer target on desktops, a touch target elsewhere. */
  get messageAction() {
    return `${platform.desktop ? "size-7" : "size-11"} rounded-md hover:bg-accent`;
  },
};

/**
 * A pressable area in one of the app's looks, its content the caller's. `divided` draws the line above a list row
 * that is not the first. `class` places it (flex, gap, width, alignment, margin), never styles it.
 */
export function Pressable(props: Omit<ButtonProps, "style" | "selectedStyle"> & { variant: keyof typeof looks; divided?: boolean }) {
  const [own, rest] = split(props, ["variant", "divided", "class"]);
  return <Button {...rest} class={`${looks[own.variant]} ${own.divided ? "border-t border-border" : ""} ${own.class ?? ""}`} />;
}
