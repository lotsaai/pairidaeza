import { Image, type JSX, signal, Text, View } from "nsh";
import { accountDisplay } from "../accountDisplay";

/** A person in a members list: their picture or initial, name and address, then `trailing` (rakazo's `PersonRow`, apps/web/src/components/spaces/PersonRow.tsx). */
export function PersonRow(props: {
  person: { name: string; email: string; image: string | null };
  badge?: JSX.Element;
  trailing?: JSX.Element;
  first?: boolean;
}) {
  const display = () => accountDisplay(props.person, props.person.email);
  const failedImage = signal<string | null>(null);
  return (
    <View class={`flex-row items-center gap-3 px-4 py-3 ${props.first ? "" : "border-t border-border"}`}>
      <View class="size-9 shrink-0 items-center justify-center overflow-hidden rounded-full border border-border bg-muted">
        <If
          when={display().image !== null && failedImage() !== display().image ? display().image : null}
          else={<Text class="text-sm font-medium text-foreground">{display().initial}</Text>}
        >
          {(src) => <Image src={src()} class="size-full" onError={() => failedImage.set(src())} />}
        </If>
      </View>
      <View class="min-w-0 flex-1">
        <View class="flex-row items-center gap-2">
          <Text class="truncate min-w-0 shrink text-sm text-foreground">{display().label}</Text>
          {props.badge}
        </View>
        <If when={display().label !== props.person.email}>
          <Text class="truncate text-[13px] text-muted-foreground">{props.person.email}</Text>
        </If>
      </View>
      {props.trailing}
    </View>
  );
}
