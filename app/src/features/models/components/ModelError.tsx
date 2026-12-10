import { Text } from "nsh";

/** A page-level error line. */
export function ModelError(props: { message?: string | null; class?: string; small?: boolean }) {
  const text = () => props.message;
  return (
    <If when={text()}>
      {(message) => (
        <Text role="alert" class={`${props.small ? "text-[13px]" : "text-sm"} text-destructive ${props.class ?? ""}`}>
          {message()}
        </Text>
      )}
    </If>
  );
}
