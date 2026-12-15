import type { ModelOAuthBegin, ModelSignInSetup as SignInSetup } from "pairidaeza/native";
import { computed, openUrl, Text, View } from "nsh";
import { Input } from "../../../components/Input";
import { Stepper, type StepperStep } from "./Stepper";
import { TextButton } from "../../../components/TextButton";

const displayHost = (url: string) => url.replace(/^https:\/\//u, "").replace(/\/$/u, "");

/**
 * Signing in with a subscription, one step at a time: any setting the provider needs turned on, then starting the
 * sign-in, then the code. The provider's page opens only from the user's press, after the code it needs is on screen.
 */
export function SubscriptionSignInSteps(props: {
  oauth: ModelOAuthBegin | null;
  setup: SignInSetup | undefined;
  startLabel: string;
  starting: boolean;
  /** Also while other work on the connection is saving. */
  disabled?: boolean;
  onStart: () => void;
  /** Drops the sign-in in progress and starts a new one, for a code that expired or was refused. */
  onRestart: () => void;
  codeCopied: boolean;
  onCopyCode: (code: string) => void;
  pasteCode: string;
  onPasteCodeChange: (code: string) => void;
  onSubmitCode: () => void;
  /** Tells the server the provider's page was opened from here, for measurement only. */
  onPageOpened?: () => void;
}) {
  const start = () => (
    <View class="mt-2 flex-row">
      <TextButton
        variant="primary"
        label={props.starting ? "Starting…" : props.startLabel}
        disabled={props.disabled ?? props.starting}
        onPress={props.onStart}
      />
    </View>
  );
  const setupStep = (): StepperStep[] => {
    const setup = props.setup;
    if (!setup) return [];
    return [
      {
        id: "setup",
        status: props.oauth ? "complete" : "current",
        title: setup.label,
        description: (
          <View class="gap-2">
            <If when={setup.note}>{(note) => <Text class="text-sm text-muted-foreground">{note()}</Text>}</If>
            <View class="flex-row">
              <TextButton label="Open settings" icon="arrow-up-right" onPress={() => void openUrl(setup.url)} />
            </View>
          </View>
        ),
      },
    ];
  };
  const steps = (oauth: ModelOAuthBegin | null): StepperStep[] => {
    if (!oauth) return [...setupStep(), { id: "start", status: "upcoming", title: "Get a sign-in code", description: start() }];
    if (oauth.mode === "device-code") {
      const host = displayHost(oauth.verificationUri);
      const minutes = Math.ceil(oauth.expiresInSeconds / 60);
      return [
        ...setupStep(),
        {
          id: "code",
          status: "current",
          title: `Enter this code at ${host}`,
          description: (
            <View>
              <Text class="mt-1 font-mono text-xl tracking-[0.2em] text-foreground">{oauth.userCode}</Text>
              <View class="mt-3 flex-row">
                <TextButton
                  variant="primary"
                  icon={props.codeCopied ? "check" : undefined}
                  label={props.codeCopied ? "Copied, open again" : "Copy code and open"}
                  onPress={() => {
                    props.onCopyCode(oauth.userCode);
                    props.onPageOpened?.();
                    void openUrl(oauth.verificationUri);
                  }}
                />
              </View>
            </View>
          ),
        },
        {
          id: "wait",
          status: "upcoming",
          title: "Waiting for you to sign in",
          description: (
            <View class="flex-row flex-wrap items-center gap-x-1">
              <Text class="text-sm text-muted-foreground">{`The code expires in about ${minutes} ${minutes === 1 ? "minute" : "minutes"}.`}</Text>
              <TextButton variant="ghost" label="Get a new code" onPress={props.onRestart} />
            </View>
          ),
        },
      ];
    }
    const host = new URL(oauth.verificationUri).hostname;
    return [
      ...setupStep(),
      {
        id: "open",
        status: "current",
        title: `Sign in at ${host}`,
        description: (
          <View class="mt-2 flex-row">
            <TextButton
              variant="primary"
              icon="arrow-up-right"
              label={`Open ${host}`}
              onPress={() => {
                props.onPageOpened?.();
                void openUrl(oauth.verificationUri);
              }}
            />
          </View>
        ),
      },
      {
        id: "paste",
        status: "upcoming",
        title: "Paste the code it shows you",
        description: (
          <View>
            <View class="mt-2 flex-row items-center gap-2">
              <Input
                class="min-w-0 flex-1"
                accessibilityLabel={`Code from ${host}`}
                placeholder="Paste code"
                autoCapitalize="none"
                autoCorrect={false}
                value={props.pasteCode}
                onChange={({ value }) => props.onPasteCodeChange(value)}
              />
              <TextButton label="Submit" disabled={props.pasteCode.trim().length === 0} onPress={props.onSubmitCode} />
            </View>
            <View class="mt-2 flex-row">
              <TextButton variant="ghost" label="Start over" onPress={props.onRestart} />
            </View>
          </View>
        ),
      },
    ];
  };
  // Built once per change, so the steps on screen are the ones whose buttons are live: a rebuild disposes the previous steps' handlers.
  const built = computed(() => steps(props.oauth));
  return (
    <If when={props.oauth || props.setup} else={start()}>
      <Stepper class="mt-2" steps={built()} completeLabel="Done" />
    </If>
  );
}
