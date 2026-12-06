import { Text } from "nsh";
import { Avatar } from "nsh/base";

/** The account's picture, or its round initial while the picture loads, when it fails and when there is none. */
export function AccountAvatar(props: { name: string; picture: string | null; size?: number }) {
  const size = () => props.size ?? 32;
  return (
    <Avatar
      src={props.picture}
      name={props.name}
      class="overflow-hidden rounded-full"
      style={{ width: size(), height: size() }}
      imageClass="size-full rounded-full"
      fallbackClass="items-center justify-center rounded-full bg-primary"
      fallback={<Text class="text-sm font-medium text-primary-foreground">{props.name.slice(0, 1).toUpperCase()}</Text>}
    />
  );
}
