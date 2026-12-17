import { Text } from "nsh";

const looks = {
  heading: "text-lg text-foreground",
  title: "text-base text-foreground",
  /** The quieter tier for side-panel groups (`text-label text-muted-foreground`). */
  label: "text-xs text-muted-foreground",
} as const;

export function SectionHeading(props: { variant?: keyof typeof looks; class?: string; children: string }) {
  return (
    <Text role="header" class={`font-medium ${looks[props.variant ?? "title"]} ${props.class ?? ""}`}>
      {props.children}
    </Text>
  );
}
