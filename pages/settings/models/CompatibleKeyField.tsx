import { type JSX, signal, Text, View } from "nsh";
import { Disclosure } from "../../../components/ui/Disclosure";

/** A hosted endpoint needs its key, so the field shows; elsewhere it stays tucked away (rakazo compatible-key-field.tsx). */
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
