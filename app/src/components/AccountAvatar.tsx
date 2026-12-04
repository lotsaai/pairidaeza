import { Text, View } from "nsh";

/** The account's round initial. */
export function AccountAvatar(props: { name: string; size?: number }) {
  const size = () => props.size ?? 32;
  return (
    <View class="items-center justify-center rounded-full bg-primary" style={{ width: size(), height: size() }}>
      <Text class="text-sm font-medium text-primary-foreground">{props.name.slice(0, 1).toUpperCase()}</Text>
    </View>
  );
}
