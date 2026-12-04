import { Text } from "nsh";

/** A page-level status line (rakazo `p.text-body.text-success role=status`). */
export function ModelNotice(props: { message: string | null; class?: string }) {
  return <If when={props.message}>{(message) => <Text class={`text-sm text-success ${props.class ?? ""}`}>{message()}</Text>}</If>;
}
