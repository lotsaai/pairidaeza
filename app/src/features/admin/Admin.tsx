import { Text, View } from "nsh";
import { Pressable } from "../../components/Pressable";
import { Icon } from "../../components/Icon";
import { Notice } from "../../components/Notice";
import { SettingsPageHeader } from "../../components/SettingsPageHeader";
import { TextButton } from "../../components/TextButton";
import { RequestError } from "../../lib/auth";
import { errorText } from "../../lib/requests";
import { DeploymentModelSettings, useDeployment } from "../models";
import { go } from "../shell";

function useAdminCheck() {
  const read = useDeployment((cause) => {
    if (cause.status === 403) go([{ name: "home" }]);
  });
  const failed = () => {
    const cause = read.error();
    return cause === undefined || (cause instanceof RequestError && cause.status === 403)
      ? null
      : errorText(cause, "Could not check admin access");
  };
  return { checking: () => read.loading(), failed, check: () => read.refetch() };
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
              <Pressable
                variant="navLink"
                class="flex-row items-center justify-between"
                accessibilityLabel="Server defaults"
                onPress={() => go([{ name: "home" }, { name: "admin" }, { name: "adminDefaults" }])}
              >
                <Text class="text-base text-foreground">Server defaults</Text>
                <Icon name="chevron-right" size={16} tone="muted-foreground" />
              </Pressable>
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
