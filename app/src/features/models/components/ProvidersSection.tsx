import { type JSX, Text, View } from "nsh";
import { SectionHeading } from "../../../components/SectionHeading";
import { modelMark } from "../model-marks";
import { allProviders, busy, connectionName, connections, openConnection, openProvider } from "../state";
import { AddProvider } from "./AddProvider";
import { ModelMarkIcon } from "./ModelMarkIcon";
import { SettingsListRow } from "./SettingsListRow";

/** Every connection the member has, with the way to add another, even for a connected provider. */
export function ProvidersSection(props: { panel?: JSX.Element }) {
  // Saving a key reorders the account's connections; this list stays put.
  const sorted = () => [...connections()].sort((left, right) => connectionName(left).localeCompare(connectionName(right)));
  return (
    <View class="gap-2.5" testID="model-providers">
      <View class="min-h-7 flex-row items-center">
        <SectionHeading variant="heading">Providers</SectionHeading>
      </View>
      <View class="overflow-hidden rounded-xl border border-border">
        <Each of={sorted()} key={(credential) => credential.id}>
          {(credential, index) => (
            <SettingsListRow
              first={index() === 0}
              testID={`model-provider-${credential().id}`}
              disabled={busy()}
              label={connectionName(credential())}
              leading={<ModelMarkIcon size={16} mark={modelMark({ provider: credential().provider })} />}
              onPress={() => openProvider(credential().id)}
            >
              <If when={credential().reconnectRequired}>
                <Text class="shrink-0 text-[13px] text-warning">Sign in again</Text>
              </If>
            </SettingsListRow>
          )}
        </Each>
        <View class={connections().length > 0 ? "border-t border-border" : ""}>
          <AddProvider providers={allProviders()} disabled={busy()} onPick={(next) => openConnection(next, null, null, "providers:add")} />
        </View>
      </View>
      {props.panel}
    </View>
  );
}
