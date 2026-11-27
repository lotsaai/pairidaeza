import { type JSX, Text, View } from "nsh";
import { Modal } from "./Modal";
import { TextButton } from "./TextButton";

/**
 * A confirmation with Cancel and one action (rakazo's `ConfirmDialog`). While `busy`, both buttons are disabled and the dialog
 * cannot be dismissed. `confirmDisabled` disables only the action.
 */
export function ConfirmDialog(props: {
  onCancel: () => void;
  title: string;
  description?: string;
  children?: JSX.Element;
  error?: string | null;
  confirmLabel: string;
  onConfirm: () => void;
  busy?: boolean;
  confirmDisabled?: boolean;
  variant?: "destructive" | "primary";
}) {
  return (
    <Modal
      open
      size="sm"
      role="alertdialog"
      accessibilityLabel={props.title}
      accessibilityDescription={props.description}
      closeOnEscape={!props.busy}
      closeOnBackdropPress={!props.busy}
      onCancel={() => {
        if (!props.busy) props.onCancel();
      }}
      class="gap-4"
    >
      <View class="gap-2">
        <Text role="header" class="text-lg font-semibold text-popover-foreground">
          {props.title}
        </Text>
        <If when={props.description}>{(d) => <Text class="text-muted-foreground">{d()}</Text>}</If>
      </View>
      {props.children}
      <If when={props.error}>
        {(error) => (
          <Text role="alert" class="text-sm text-destructive">
            {error()}
          </Text>
        )}
      </If>
      <View class="flex-row justify-end gap-2">
        <TextButton label="Cancel" disabled={props.busy} onPress={props.onCancel} />
        <TextButton
          label={props.confirmLabel}
          variant={props.variant ?? "destructive"}
          disabled={props.busy || props.confirmDisabled}
          onPress={props.onConfirm}
        />
      </View>
    </Modal>
  );
}
