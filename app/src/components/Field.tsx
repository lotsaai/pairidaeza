import { type JSX, Text, View } from "nsh";

/** A labeled form field. */
export function Field(props: { label: string; children: JSX.Element }) {
  return (
    <View class="gap-2">
      <Text class="text-sm leading-none font-medium text-muted-foreground">{props.label}</Text>
      {props.children}
    </View>
  );
}
