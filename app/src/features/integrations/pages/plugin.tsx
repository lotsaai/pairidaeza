// A plugin's page: its apps (the MCP connector) and its skills, each added on its own.
import { type JSX, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { FailureNote } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { TextButton } from "../../../components/TextButton";
import { ExternalLink } from "../components/ExternalLink";
import { mainRoute } from "../../shell";
import { failureText } from "../../../components/FailureNote";
import { botById } from "../../bots";
import type { CatalogPlugin as Plugin, PluginPart } from "pairidaeza/native";
import { assign, installOf, isAssigned, pluginBySource, setPart, signInPlugin } from "../catalog";
import { confirmRemove, Logo } from "../components/parts";

/** Skills listed before "# more". */
const SKILLS_SHOWN = 5;

/** A repo link: `repo#subdir` lives under `tree/HEAD/subdir`. */
const sourceHref = (source: string) => {
  const [repo, subdir] = source.split("#");
  return subdir ? `${repo}/tree/HEAD/${subdir}` : repo;
};

/** The recipe open under a skill, by plugin source and skill name. */
const recipe = signal<string | null>(null);
const allSkills = signal(false);

function Heading(props: { title: string; count: number }) {
  return (
    <View class="flex-row gap-2">
      <Text role="header" class="font-medium text-foreground">
        {props.title}
      </Text>
      <Text class="text-muted-foreground">{props.count}</Text>
    </View>
  );
}

function Rows(props: { children: JSX.Element }) {
  return <View class="overflow-hidden rounded-xl border border-border">{props.children}</View>;
}

function AppsSection(props: {
  plugin: Plugin;
  botId: string | undefined;
  signingIn: string | null;
  assigning: string | null;
  onSignIn: (server: string) => void;
  onAssign: (botId: string, server: string) => void;
}) {
  const install = () => installOf(props.plugin.source);
  const listed = () => Boolean(install()?.parts.includes("connector"));
  return (
    <View class="gap-2">
      <Heading title="Apps" count={props.plugin.servers.length} />
      <Rows>
        <Each of={props.plugin.servers} key={(s) => s.name}>
          {(server, index) => (
            <View class={`flex-row items-center gap-3 px-4 py-3 ${index() > 0 ? "border-t border-border" : ""}`}>
              <Icon name="plug" size={16} tone="muted-foreground" />
              <View class="min-w-0 flex-1">
                <Text class="truncate font-medium text-foreground">{server().name}</Text>
                <If when={server().endpoint}>{(e) => <Text class="truncate text-sm text-muted-foreground">{e()}</Text>}</If>
              </View>
              <If when={listed()}>
                <If
                  when={install()?.signedIn.includes(server().name)}
                  else={
                    <TextButton
                      variant="secondary"
                      label="Sign in"
                      busyLabel="Signing in…"
                      disabled={!!props.signingIn}
                      loading={props.signingIn === server().name}
                      onPress={() => props.onSignIn(server().name)}
                    />
                  }
                >
                  <Icon name="check" size={16} tone="success" />
                  <Text class="text-sm text-success">Connected</Text>
                </If>
                <If when={props.botId}>
                  {(botId) => (
                    <If
                      when={!isAssigned(botId(), props.plugin.source, server().name)}
                      else={<Text class="text-sm text-muted-foreground">In this bot</Text>}
                    >
                      <TextButton
                        variant="secondary"
                        label="Use in this bot"
                        busyLabel="Adding…"
                        disabled={!!props.assigning}
                        loading={props.assigning === server().name}
                        onPress={() => props.onAssign(botId(), server().name)}
                      />
                    </If>
                  )}
                </If>
              </If>
            </View>
          )}
        </Each>
      </Rows>
    </View>
  );
}

function SkillsSection(props: {
  plugin: Plugin;
  skillPack: boolean;
  pendingPart: PluginPart | null;
  onPart: (part: PluginPart, on: boolean) => void;
}) {
  const skillsOn = () => Boolean(installOf(props.plugin.source)?.parts.includes("skills"));
  const shown = () => (allSkills() ? props.plugin.skills : props.plugin.skills.slice(0, SKILLS_SHOWN));
  const more = () => props.plugin.skills.length - shown().length;
  return (
    <View class="gap-2">
      <View class="flex-row items-center justify-between gap-3">
        <Heading title="Skills" count={props.plugin.skills.length} />
        <If when={!props.skillPack}>
          <TextButton
            variant="secondary"
            label={skillsOn() ? "Remove skills" : "Add skills"}
            busyLabel={skillsOn() ? "Removing…" : "Adding…"}
            disabled={!!props.pendingPart}
            loading={props.pendingPart === "skills"}
            onPress={() => props.onPart("skills", !skillsOn())}
          />
        </If>
      </View>
      <Rows>
        <Each of={shown()} key={(s) => s.name}>
          {(skill, index) => (
            <View class={index() > 0 ? "border-t border-border" : ""}>
              <Button
                accessibilityLabel={skill().name}
                disabled={!skillsOn()}
                onPress={() => recipe.update((open) => (open === skill().name ? null : skill().name))}
                class="flex-row items-center gap-3 px-4 py-3 hover:bg-accent/60"
              >
                <Icon name="file-text" size={16} tone="muted-foreground" />
                <View class="min-w-0 flex-1">
                  <Text class="truncate font-medium text-foreground">{skill().name}</Text>
                  <Text class="truncate text-sm text-muted-foreground">{skill().description}</Text>
                </View>
              </Button>
              <If when={skillsOn() && recipe() === skill().name && skill().content}>
                {(content) => <Text class="border-t border-border px-4 py-3 font-mono text-sm text-foreground">{content()}</Text>}
              </If>
            </View>
          )}
        </Each>
        <If when={more() > 0}>
          <View class="items-end px-2 py-1.5">
            <TextButton variant="ghost" label={`${more()} more`} onPress={() => allSkills.set(true)} />
          </View>
        </If>
      </Rows>
    </View>
  );
}

function Body(props: { plugin: Plugin }) {
  const pendingPart = signal<PluginPart | null>(null);
  const signingIn = signal<string | null>(null);
  const assigning = signal<string | null>(null);
  const error = signal<string | null>(null);
  let retry: () => void = () => {};
  const changePart = async (part: PluginPart, on: boolean) => {
    if (pendingPart()) return;
    pendingPart.set(part);
    error.set(null);
    retry = () => void changePart(part, on);
    try {
      await setPart(props.plugin.source, part, on);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      pendingPart.set(null);
    }
  };
  const signIn = async (server: string) => {
    if (signingIn()) return;
    signingIn.set(server);
    error.set(null);
    retry = () => void signIn(server);
    try {
      await signInPlugin(props.plugin.source, [server]);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      signingIn.set(null);
    }
  };
  const assignServer = async (bot: string, server: string) => {
    if (assigning()) return;
    assigning.set(server);
    error.set(null);
    retry = () => void assignServer(bot, server);
    try {
      await assign(bot, props.plugin.source, server);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      assigning.set(null);
    }
  };
  // The bot of the chat on screen, when it is a bot's own chat.
  const botId = () => {
    const main = mainRoute();
    return main?.name === "chat" ? botById(main.id)?.id : undefined;
  };
  const install = () => installOf(props.plugin.source);
  // Without a connector there is nothing to connect, so the page adds the skills instead.
  const skillPack = props.plugin.servers.length === 0;
  const headerPart: PluginPart = skillPack ? "skills" : "connector";
  const headerOn = () => Boolean(install()?.parts.includes(headerPart));
  return (
    <View class="gap-7">
      <View class="flex-row items-start gap-4">
        <Logo name={props.plugin.displayName} large />
        <View class="min-w-0 flex-1 gap-1 pt-1">
          <Text role="header" class="truncate text-xl font-semibold text-foreground">
            {props.plugin.displayName}
          </Text>
          <ExternalLink label="View source" href={sourceHref(props.plugin.source)} />
        </View>
        <If
          when={headerOn()}
          else={
            <TextButton
              variant="primary"
              label={skillPack ? "Add" : "Connect"}
              busyLabel={skillPack ? "Adding…" : "Connecting…"}
              disabled={!!pendingPart()}
              loading={pendingPart() === headerPart}
              onPress={() => void changePart(headerPart, true)}
            />
          }
        >
          <TextButton
            variant="secondary"
            label="Remove"
            busyLabel="Removing…"
            disabled={!!pendingPart()}
            loading={pendingPart() === headerPart}
            onPress={() => void confirmRemove(props.plugin.displayName).then((yes) => yes && void changePart(headerPart, false))}
          />
        </If>
      </View>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => retry()} />
      <If when={props.plugin.description}>{(d) => <Text class="text-muted-foreground">{d()}</Text>}</If>
      <If when={!skillPack}>
        <AppsSection
          plugin={props.plugin}
          botId={botId()}
          signingIn={signingIn()}
          assigning={assigning()}
          onSignIn={(server) => void signIn(server)}
          onAssign={(bot, server) => void assignServer(bot, server)}
        />
      </If>
      <If when={props.plugin.skills.length > 0}>
        <SkillsSection
          plugin={props.plugin}
          skillPack={skillPack}
          pendingPart={pendingPart()}
          onPart={(part, on) => void changePart(part, on)}
        />
      </If>
    </View>
  );
}

export function PluginDetail(props: { source: string }) {
  return <If when={pluginBySource(props.source)}>{(plugin) => <Body plugin={plugin()} />}</If>;
}
