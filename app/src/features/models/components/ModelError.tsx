import { Text } from "nsh";
import { failedOp, type OpRef } from "../../../lib/ops";

/** A page-level error line (rakazo `p.text-body.text-destructive role=alert`): `message` when set, else the copy of a failed operation. `small` is `text-body-sm`. */
export function ModelError(props: { message?: string | null; op?: OpRef; copy?: string; class?: string; small?: boolean }) {
  const text = () => props.message ?? (props.op && failedOp(props.op) ? props.copy : null);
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
