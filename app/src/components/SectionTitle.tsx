import { type JSX, Text } from "nsh";

/** A section title in panels and settings. */
export function SectionTitle(props: { children: JSX.Element }) {
  return (
    <Text role="header" class="px-1 text-sm font-medium text-muted-foreground">
      {props.children}
    </Text>
  );
}
