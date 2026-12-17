import { signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "../../components/Icon";
import { Notice } from "../../components/Notice";
import { SettingsPageHeader } from "../../components/SettingsPageHeader";
import { TextButton } from "../../components/TextButton";
import { RequestError } from "../../lib/auth";
import { errorText } from "../../lib/requests";
import { DeploymentModelSettings, loadDeployment } from "../models";
import { go } from "../shell";

function useAdminCheck() {
  const checking = signal(true);
  const failed = signal<string | null>(null);
  const check = () => {
    checking.set(true);
    failed.set(null);
    void loadDeployment().then(
      () => checking.set(false),
      (cause) => {
        checking.set(false);
        if (cause instanceof RequestError && cause.status === 403) go([{ name: "home" }]);
        else failed.set(errorText(cause, "Could not check admin access"));
      },
    );
  };
  check();
  return { checking, failed, check };
}

function AccessFailure(props: { message: string; retrying: boolean; onRetry: () => void }) {
  return (
    <View class="gap-3">
      <Notice>{props.message}</Notice>
      <View class="flex-row">
        <TextButton variant="default" label="Retry" disabled={props.retrying} onPress={props.onRetry} />
      </View>
    </View>
  );
}

export function AdminPage() {
  const access = useAdminCheck();
  return (
    <View class="min-w-0 flex-1 gap-6 bg-background px-4 py-6">
      <SettingsPageHeader title="Admin" onBack={() => go([{ name: "home" }])} />
      <If when={!access.checking() || access.failed()}>
        <If
          when={access.failed()}
          else={
            <View class="gap-1">
              <Button
                class="min-h-11 flex-row items-center justify-between rounded-lg px-3 hover:bg-accent"
                accessibilityLabel="Server defaults"
                onPress={() => go([{ name: "home" }, { name: "admin" }, { name: "adminDefaults" }])}
              >
                <Text class="text-base text-foreground">Server defaults</Text>
                <Icon name="chevron-right" size={16} tone="muted-foreground" />
              </Button>
            </View>
          }
        >
          {(message) => <AccessFailure message={message()} retrying={access.checking()} onRetry={access.check} />}
        </If>
      </If>
    </View>
  );
}

export function AdminDefaultsPage() {
  const access = useAdminCheck();
  return (
    <View class="min-w-0 flex-1 gap-6 bg-background px-4 py-6">
      <SettingsPageHeader title="Server defaults" onBack={() => go([{ name: "home" }, { name: "admin" }])} />
      <If when={access.failed()} else={<DeploymentModelSettings />}>
        {(message) => <AccessFailure message={message()} retrying={access.checking()} onRetry={access.check} />}
      </If>
    </View>
  );
}
