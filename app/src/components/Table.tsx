import type { JSX } from "nsh";
import {
  Table as BaseTable,
  TableBody as BaseTableBody,
  TableCell as BaseTableCell,
  TableHead as BaseTableHead,
  TableHeader as BaseTableHeader,
  TableRow as BaseTableRow,
} from "nsh/base";

/** A table that screen readers name `label`: a `TableHeader` row, then a `TableBody`. */
export function Table(props: { label: string; children: JSX.Element }) {
  return <BaseTable accessibilityLabel={props.label}>{props.children}</BaseTable>;
}

export function TableHeader(props: { children: JSX.Element }) {
  return <BaseTableHeader>{props.children}</BaseTableHeader>;
}

export function TableBody(props: { children: JSX.Element }) {
  return <BaseTableBody>{props.children}</BaseTableBody>;
}

/** A row, ruled off from the next unless `last`. */
export function TableRow(props: { last?: boolean; children: JSX.Element }) {
  return <BaseTableRow class={`flex-row ${props.last ? "" : "border-b border-border"}`}>{props.children}</BaseTableRow>;
}

/** A column's heading; `numeric` ones end-align. `class` sizes it (flex). */
export function TableHead(props: { numeric?: boolean; class?: string; children: JSX.Element }) {
  return (
    <BaseTableHead class={`${props.numeric ? "items-end px-2 py-2" : "px-2 py-2.5"} ${props.class ?? ""}`}>{props.children}</BaseTableHead>
  );
}

/** A cell; `numeric` ones end-align. `class` sizes it (flex). */
export function TableCell(props: { numeric?: boolean; class?: string; children: JSX.Element }) {
  return (
    <BaseTableCell class={`${props.numeric ? "items-end px-2 py-2" : "px-2 py-2.5"} ${props.class ?? ""}`}>{props.children}</BaseTableCell>
  );
}
