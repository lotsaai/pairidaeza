// A connected app's page: its accounts, adding another, its tools, and uninstalling it.
import { signal, Text, View } from "nsh";

import { Disclosure } from "../../../components/Disclosure";
import { Input } from "../../../components/Input";
import { FailureNote } from "../../../components/FailureNote";

import { TextButton } from "../../../components/TextButton";

import type { CatalogApp as App } from "pairidaeza/native";
import { accountsOf, addAccount, removeAccount, renameAccount, toolLabel, uninstallApp } from "../catalog";
import { confirmRemove, Logo } from "../components/parts";

const toolsOpen = signal(false);

export function ConnectorDetail(props: { app: App }) {
  return (
    <View class="gap-5">
      <View class="flex-row items-center gap-3">
        <Logo name={props.app.name} />
        <Text role="header" class="min-w-0 flex-1 truncate text-lg font-medium text-foreground">
          {props.app.name}
        </Text>
        <TextButton
          variant="secondary"
          label="Uninstall"
          busyLabel="Uninstalling…"
          op={{ kind: "app.uninstall", target: props.app.id }}
          onPress={() => void confirmRemove(props.app.name).then((yes) => yes && void uninstallApp(props.app.id))}
        />
      </View>
      <FailureNote kind="app.uninstall" target={props.app.id} />
      <View class="gap-1">
        <Each of={accountsOf(props.app.id)} key="index">
          {(label, index) => (
            <View>
              <View class="flex-row items-center gap-2">
                <Input
                  accessibilityLabel="Account label"
                  value={label()}
                  onChange={({ value }) => void renameAccount(props.app.id, index(), value)}
                  variant="inline"
                  class="min-w-0 flex-1"
                />
                <TextButton
                  variant="ghost"
                  label="Remove"
                  busyLabel="Removing…"
                  op={{ kind: "account.remove", target: `${props.app.id}:${index()}` }}
                  accessibilityLabel={`Remove account ${label()}`}
                  onPress={() => void removeAccount(props.app.id, index())}
                />
              </View>
              <FailureNote kind={["account.rename", "account.remove"]} target={`${props.app.id}:${index()}`} />
            </View>
          )}
        </Each>
        <View class="items-start">
          <TextButton
            variant="ghost"
            icon="plus"
            label="Add another"
            busyLabel="Adding…"
            accessibilityLabel="Add another"
            op={{ kind: "account.add", target: props.app.id }}
            onPress={() => void addAccount(props.app.id)}
          />
        </View>
        <FailureNote kind="account.add" target={props.app.id} />
      </View>
      <If when={props.app.tools.length > 0}>
        <Disclosure
          label={props.app.tools.length === 1 ? "1 tool" : `${props.app.tools.length} tools`}
          open={toolsOpen()}
          onToggle={() => toolsOpen.update((o) => !o)}
        >
          <View class="flex-row flex-wrap gap-1.5 pt-3">
            <Each of={props.app.tools} key={(t) => t}>
              {(tool) => (
                <View class="rounded-full bg-secondary px-2.5 py-1">
                  <Text class="text-xs text-secondary-foreground">{toolLabel(tool(), props.app)}</Text>
                </View>
              )}
            </Each>
          </View>
        </Disclosure>
      </If>
    </View>
  );
}
