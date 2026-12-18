// What every Integrations view shares: logos, rows, tiles and the removal confirmation.
import { type JSX, signal, Text, View } from "nsh";
import { AlertDialog } from "../../../components/AlertDialog";
import { Pressable } from "../../../components/Pressable";
import { FailureNote } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { SectionTitle } from "../../../components/SectionTitle";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { wide } from "../../shell";
import type { CatalogApp as App, CatalogPlugin as Plugin } from "pairidaeza/native";
import { connectApp, isConnected } from "../catalog";
import { go } from "../route";

/** The first letter on a tile: the app's brand mark stands in until it has one. */
export function Logo(props: { name: string; large?: boolean }) {
  return (
    <View
      class={`${props.large ? "size-14 rounded-2xl" : "size-10 rounded-xl"} shrink-0 items-center justify-center border border-border bg-muted`}
    >
      <Text class={`${props.large ? "text-2xl" : "text-base"} font-semibold text-foreground`}>{props.name.slice(0, 1).toUpperCase()}</Text>
    </View>
  );
}

/** A list row: logo, name and a line under it, with trailing actions; it opens when `onOpen` is given. */
export function Row(props: {
  name: string;
  detail?: string;
  status?: JSX.Element;
  mark?: JSX.Element;
  openLabel?: string;
  onOpen?: () => void;
  children?: JSX.Element;
}) {
  const body = () => (
    <>
      {props.mark ?? <Logo name={props.name} />}
      <View class="min-w-0 flex-1 gap-0.5">
        <Text class="truncate font-medium text-foreground">{props.name}</Text>
        <If when={props.detail}>{(d) => <Text class="truncate text-sm text-muted-foreground">{d()}</Text>}</If>
        {props.status}
      </View>
    </>
  );
  return (
    <View class="min-w-0 flex-row items-center gap-3 rounded-xl px-2.5 py-2 hover:bg-accent/60">
      <If when={props.onOpen} else={<View class="min-w-0 flex-1 flex-row items-center gap-3">{body()}</View>}>
        {(open) => (
          <Pressable
            variant="plain"
            accessibilityLabel={props.openLabel}
            onPress={() => open()()}
            class="min-w-0 flex-1 flex-row items-center gap-3"
          >
            {body()}
          </Pressable>
        )}
      </If>
      {props.children}
    </View>
  );
}

/** Two columns of rows on wide windows, one on phones. */
export function Grid(props: { children: JSX.Element }) {
  return <View class="flex-row flex-wrap">{props.children}</View>;
}

export function Cell(props: { children: JSX.Element }) {
  return <View class={wide() ? "w-1/2" : "w-full"}>{props.children}</View>;
}

/** An app in the catalog with its Add or Added button; a connected app opens its page. */
export function AppTile(props: { app: App }) {
  const loading = signal(false);
  const error = signal<string | null>(null);
  const connect = async () => {
    if (loading()) return;
    loading.set(true);
    error.set(null);
    try {
      await connectApp(props.app.id);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      loading.set(false);
    }
  };
  const added = () => isConnected(props.app.id);
  const open = () => go({ name: "connector", id: props.app.id });
  return (
    <View>
      <Row name={props.app.name} openLabel={`Open ${props.app.name}`} onOpen={added() ? open : undefined}>
        <TextButton
          variant="secondary"
          label={added() ? "Added" : "Add"}
          busyLabel="Adding…"
          loading={loading()}
          accessibilityLabel={`${added() ? "Added" : "Add"} ${props.app.name}`}
          onPress={() => (added() ? open() : void connect())}
        />
      </Row>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void connect()} class="px-2.5" />
    </View>
  );
}

/** A marketplace plugin: its page opens from the row or its Add button. */
export function PluginRow(props: { plugin: Plugin; installed: boolean }) {
  const open = () => go({ name: "plugin", source: props.plugin.source });
  return (
    <Row name={props.plugin.displayName} detail={props.plugin.description} openLabel={`Open ${props.plugin.displayName}`} onOpen={open}>
      <TextButton
        variant="secondary"
        label={props.installed ? "Added" : "Add"}
        accessibilityLabel={`${props.installed ? "Added" : "Add"} ${props.plugin.displayName}`}
        onPress={open}
      />
    </Row>
  );
}

/** A group's heading, with a link to all of it when it has more. */
export function Section(props: { title: string; action?: JSX.Element; children: JSX.Element }) {
  return (
    <View class="mt-8 gap-2">
      <View class="flex-row items-center justify-between px-2.5">
        <SectionTitle>{props.title}</SectionTitle>
        {props.action}
      </View>
      {props.children}
    </View>
  );
}

/** One line of status: a mark and its words. */
export function ConnectionStatus(props: { state: "connected" | "needs-sign-in" }) {
  const connected = () => props.state === "connected";
  return (
    <View class="flex-row items-center gap-1">
      <Icon name={connected() ? "check" : "triangle-alert"} size={14} tone={connected() ? "success" : "warning"} />
      <Text class={`truncate text-sm ${connected() ? "text-success" : "text-warning"}`}>{connected() ? "Connected" : "Needs sign-in"}</Text>
    </View>
  );
}

/** Asks before removing something every space shares: connectors belong to the account. */
export async function confirmRemove(name: string) {
  const { action } = await AlertDialog.show({
    title: "Remove from every space?",
    description: name,
    actions: [
      { label: "Cancel", role: "cancel", id: "cancel" },
      { label: "Remove", role: "destructive", id: "yes" },
    ],
  });
  return action === "yes";
}
