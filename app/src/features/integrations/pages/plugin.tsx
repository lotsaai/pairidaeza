// A plugin's page: its apps (the MCP connector) and its skills, each added on its own.
import { type JSX, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { FailureNote } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { TextButton } from "../../../components/TextButton";
import { ExternalLink } from "../components/ExternalLink";
import { mainRoute } from "../../shell";
import { pendingOp } from "../../../lib/ops";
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

/** What a pending operation is about (its payload): only the button that started it spins; its siblings wait disabled. */
const pendingPayload = <T,>(kind: string, target: string) => pendingOp({ kind, target })?.payload as T | undefined;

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

function AppsSection(props: { plugin: Plugin; botId: string | undefined }) {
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
                      disabled={pendingPayload("plugin.signIn", props.plugin.source) !== undefined}
                      busy={pendingPayload<{ servers: string[] }>("plugin.signIn", props.plugin.source)?.servers.includes(server().name)}
                      onPress={() => void signInPlugin(props.plugin.source, [server().name])}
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
                        disabled={pendingPayload("bot.assignServer", botId()) !== undefined}
                        busy={
                          pendingPayload<{ source: string; server: string }>("bot.assignServer", botId())?.server === server().name &&
                          pendingPayload<{ source: string; server: string }>("bot.assignServer", botId())?.source === props.plugin.source
                        }
                        onPress={() => void assign(botId(), props.plugin.source, server().name)}
                      />
                    </If>
                  )}
                </If>
              </If>
            </View>
          )}
        </Each>
      </Rows>
      <If when={props.botId}>{(botId) => <FailureNote kind="bot.assignServer" target={botId()} />}</If>
    </View>
  );
}

function SkillsSection(props: { plugin: Plugin; skillPack: boolean }) {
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
            disabled={pendingPayload("plugin.setPart", props.plugin.source) !== undefined}
            busy={pendingPayload<{ part: PluginPart }>("plugin.setPart", props.plugin.source)?.part === "skills"}
            onPress={() => void setPart(props.plugin.source, "skills", !skillsOn())}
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
              disabled={pendingPayload("plugin.setPart", props.plugin.source) !== undefined}
              busy={pendingPayload<{ part: PluginPart }>("plugin.setPart", props.plugin.source)?.part === headerPart}
              onPress={() => void setPart(props.plugin.source, headerPart, true)}
            />
          }
        >
          <TextButton
            variant="secondary"
            label="Remove"
            busyLabel="Removing…"
            disabled={pendingPayload("plugin.setPart", props.plugin.source) !== undefined}
            busy={pendingPayload<{ part: PluginPart }>("plugin.setPart", props.plugin.source)?.part === headerPart}
            onPress={() =>
              void confirmRemove(props.plugin.displayName).then((yes) => yes && void setPart(props.plugin.source, headerPart, false))
            }
          />
        </If>
      </View>
      <FailureNote kind={["plugin.setPart", "plugin.signIn"]} target={props.plugin.source} />
      <If when={props.plugin.description}>{(d) => <Text class="text-muted-foreground">{d()}</Text>}</If>
      <If when={!skillPack}>
        <AppsSection plugin={props.plugin} botId={botId()} />
      </If>
      <If when={props.plugin.skills.length > 0}>
        <SkillsSection plugin={props.plugin} skillPack={skillPack} />
      </If>
    </View>
  );
}

export function PluginDetail(props: { source: string }) {
  return <If when={pluginBySource(props.source)}>{(plugin) => <Body plugin={plugin()} />}</If>;
}
