// A connected app's page: its accounts, adding another, its tools, and uninstalling it.
import { signal, Text, View } from "nsh";

import { Disclosure } from "../../../components/Disclosure";
import { Input } from "../../../components/Input";
import { FailureNote } from "../../../components/FailureNote";

import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";

import type { CatalogApp as App } from "pairidaeza/native";
import { accountsOf, addAccount, removeAccount, renameAccount, toolLabel, uninstallApp } from "../catalog";
import { confirmRemove, Logo } from "../components/parts";

const toolsOpen = signal(false);

export function ConnectorDetail(props: { app: App }) {
  const pending = signal<string | null>(null);
  const error = signal<string | null>(null);
  let retry: () => void = () => {};
  const uninstall = async () => {
    pending.set("uninstall");
    error.set(null);
    retry = () => void uninstall();
    try {
      await uninstallApp(props.app.id);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      pending.set(null);
    }
  };
  const add = async () => {
    pending.set("add");
    error.set(null);
    retry = () => void add();
    try {
      await addAccount(props.app.id);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      pending.set(null);
    }
  };
  const remove = async (index: number) => {
    pending.set(`remove:${index}`);
    error.set(null);
    retry = () => void remove(index);
    try {
      await removeAccount(props.app.id, index);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      pending.set(null);
    }
  };
  const rename = async (index: number, value: string) => {
    error.set(null);
    retry = () => void rename(index, value);
    try {
      await renameAccount(props.app.id, index, value);
    } catch (e) {
      error.set(failureText(e));
    }
  };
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
          loading={pending() === "uninstall"}
          disabled={!!pending()}
          onPress={() => void confirmRemove(props.app.name).then((yes) => yes && void uninstall())}
        />
      </View>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => retry()} />
      <View class="gap-1">
        <Each of={accountsOf(props.app.id)} key="index">
          {(label, index) => (
            <View>
              <View class="flex-row items-center gap-2">
                <Input
                  accessibilityLabel="Account label"
                  value={label()}
                  onChange={({ value }) => void rename(index(), value)}
                  variant="inline"
                  class="min-w-0 flex-1"
                />
                <TextButton
                  variant="ghost"
                  label="Remove"
                  busyLabel="Removing…"
                  loading={pending() === `remove:${index()}`}
                  disabled={!!pending()}
                  accessibilityLabel={`Remove account ${label()}`}
                  onPress={() => void remove(index())}
                />
              </View>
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
            loading={pending() === "add"}
            disabled={!!pending()}
            onPress={() => void add()}
          />
        </View>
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
