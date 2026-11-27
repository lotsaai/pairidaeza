import { View } from "nsh";
import { type ModelOAuthBegin, SubscriptionSignInSteps } from "../../components/settings/SubscriptionSignInSteps";
import { TextButton } from "../../components/ui/TextButton";
import { useCopyText } from "../../components/settings/useCopyText";

/** The sign-in a voice provider runs through Models: what is in progress, and how to start, replace, finish or report it. */
export type VoiceSignIn = {
  oauth: ModelOAuthBegin | null;
  /** The sign-in is starting. */
  pending: boolean;
  pasteCode: string;
  setPasteCode: (code: string) => void;
  start: (provider: string) => void;
  /** Drops the sign-in in progress. */
  cancel: () => void;
  submitCode: () => void;
};

/** What a voice provider offers in place of a key: the account's model connections, or the sign-in that adds one. */
export function VoiceModelConnectionActions(props: {
  provider: string;
  choices: { value: string; title: string }[];
  signInLabel?: string;
  linked: boolean;
  disabled: boolean;
  signIn: VoiceSignIn;
  onChoose: (credentialId: string) => void;
}) {
  const code = useCopyText();
  const start = () => props.signIn.start(props.provider);
  return (
    <If
      when={props.signInLabel}
      else={
        <If when={props.choices.length > 0}>
          <View class="mt-5 flex-row flex-wrap items-center gap-2">
            <Each of={props.choices} key={(item) => item.value}>
              {(item) => (
                <TextButton
                  variant={props.choices.length === 1 && !props.linked ? "primary" : "default"}
                  label={`Use ${item().title}`}
                  disabled={props.disabled}
                  onPress={() => props.onChoose(item().value)}
                />
              )}
            </Each>
          </View>
        </If>
      }
    >
      {(label) => (
        <View class="mt-5">
          <SubscriptionSignInSteps
            oauth={props.signIn.oauth}
            setup={undefined}
            startLabel={label()}
            starting={props.signIn.pending}
            disabled={props.disabled}
            onStart={start}
            onRestart={() => {
              props.signIn.cancel();
              start();
            }}
            codeCopied={code.copied()}
            onCopyCode={(text) => void code.copy(text)}
            pasteCode={props.signIn.pasteCode}
            onPasteCodeChange={props.signIn.setPasteCode}
            onSubmitCode={props.signIn.submitCode}
          />
        </View>
      )}
    </If>
  );
}
