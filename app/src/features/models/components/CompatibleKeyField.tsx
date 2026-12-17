import { type JSX, signal, Text, View } from "nsh";
import { Disclosure } from "../../../components/Disclosure";

export function CompatibleKeyField(props: { keyRequired: boolean; children: JSX.Element }) {
  const open = signal(false);
  return (
    <If
      when={props.keyRequired}
      else={
        <Disclosure variant="summary" label="API key" open={open()} onToggle={() => open.update((value) => !value)}>
          {props.children}
        </Disclosure>
      }
    >
      <View>
        <Text class="text-sm text-muted-foreground">API key</Text>
        {props.children}
      </View>
    </If>
  );
}
