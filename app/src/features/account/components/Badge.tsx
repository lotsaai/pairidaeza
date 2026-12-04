import { Text, View } from "nsh";

const badgeVariants = {
  secondary: { box: "border-transparent bg-secondary", label: "text-secondary-foreground" },
  outline: { box: "border-border", label: "text-foreground" },
} as const;

/** A small pill label (rakazo's `Badge`, packages/ui-web/src/components/ui/badge.tsx:7-25: `secondary` and `outline`). */
export function Badge(props: { label: string; variant: keyof typeof badgeVariants }) {
  return (
    <View class={`h-5 shrink-0 items-center justify-center rounded-full border px-2 py-0.5 ${badgeVariants[props.variant].box}`}>
      <Text class={`text-xs font-medium whitespace-nowrap ${badgeVariants[props.variant].label}`}>{props.label}</Text>
    </View>
  );
}
