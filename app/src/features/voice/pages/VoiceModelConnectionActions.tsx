import { View } from "nsh";
import { TextButton } from "../../../components/TextButton";

/** The account's model connections a voice provider can use in place of a key (rakazo voice-model-connection-actions.tsx). */
export function VoiceModelConnectionActions(props: {
  choices: { id: string; label: string }[];
  linked: boolean;
  disabled: boolean;
  onChoose: (credentialId: string) => void;
}) {
  return (
    <If when={props.choices.length > 0}>
      <View class="mt-5 flex-row flex-wrap items-center gap-2">
        <Each of={props.choices} key={(item) => item.id}>
          {(item) => (
            <TextButton
              variant={props.choices.length === 1 && !props.linked ? "primary" : "default"}
              label={`Use ${item().label}`}
              disabled={props.disabled}
              onPress={() => props.onChoose(item().id)}
            />
          )}
        </Each>
      </View>
    </If>
  );
}
