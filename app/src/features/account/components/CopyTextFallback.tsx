import { Input } from "../../../components/Input";
import { Modal } from "../../../components/Modal";

export function CopyTextFallback(props: { onDismiss: () => void; text: string; label: string }) {
  return (
    <Modal open size="sm" title={props.label} dismissLabel="Close" onDismiss={props.onDismiss} onCancel={props.onDismiss}>
      <Input readonly multiline autoFocus selectTextOnFocus accessibilityLabel={props.label} value={props.text} class="mt-4 h-44" />
    </Modal>
  );
}
