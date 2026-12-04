import { locale, signal, Text, View } from "nsh";
import { needsServer } from "../../../components/needsServer";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";

/** One recorded action (rakazo's `AuditEvent`, packages/contracts/src/account/audit-events.ts:15-35). */
interface AuditEvent {
  id: string;
  createdAt: string;
  actorType: "user" | "bot" | "system";
  actorId: string | null;
  actorLabel: string | null;
  /** A stable dotted name such as `tool.call` or `credential.deleted`. */
  action: string;
  targetType: string | null;
  targetId: string | null;
  targetLabel: string | null;
  outcome: "success" | "failure" | "denied";
  metadata: Record<string, string | number | boolean | null>;
}

/** Metadata keys that name what changed or what was decided (rakazo's `IDENTIFYING_KEYS`, AuditLog.tsx:15). */
const IDENTIFYING_KEYS = ["connectorId", "connectionId", "provider", "serverId", "id", "botId", "name", "decision"];

function detailLabels(event: AuditEvent): string[] {
  const target = [event.targetLabel, event.targetId, event.targetType].find(Boolean);
  const labels = [target, ...IDENTIFYING_KEYS.map((key) => event.metadata[key])].filter(
    (value): value is string => typeof value === "string" && value.length > 0,
  );
  return [...new Set(labels)];
}

/** The events read so far, newest first. The server holds them; this build has none to read, so the list starts empty. `null` is "not read yet". */
const events = signal<AuditEvent[] | null>([]);
/** The cursor of the next page, null on the last. */
const nextCursor = signal<string | null>(null);
const loadError = signal<string | null>(null);
const exportError = signal<string | null>(null);

/** The organization's activity log, newest first, on its own page (rakazo's `AuditLog`, apps/web/src/components/audit/AuditLog.tsx). */
export function AuditLog(props: { onBack: () => void }) {
  return (
    <View class="gap-4">
      <SettingsPageHeader
        title="Activity log"
        onBack={props.onBack}
        trailing={<TextButton label="Export" disabled={events() === null || loadError() !== null} onPress={() => needsServer("Export")} />}
      />
      <If when={loadError()}>
        {(message) => (
          <Text role="alert" class="text-[13px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <If when={exportError()}>
        {(message) => (
          <Text role="alert" class="text-[13px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <If when={(events()?.length ?? 0) > 0}>
        <View class="overflow-hidden rounded-xl border border-border">
          <Each of={events() ?? []} key={(event) => event.id}>
            {(event, index) => (
              <View class={`px-4 py-3 ${index() === 0 ? "" : "border-t border-border"}`}>
                <View class="flex-row flex-wrap justify-between gap-x-4">
                  <Text class="min-w-0 text-sm text-foreground">{event().action}</Text>
                  <If when={event().outcome !== "success"}>
                    <Text class="text-sm text-muted-foreground">{event().outcome}</Text>
                  </If>
                </View>
                <View class="flex-row flex-wrap justify-between gap-x-4">
                  <View class="min-w-0 flex-row flex-wrap gap-x-3">
                    <Text class="text-[13px] text-muted-foreground">
                      {[event().actorLabel, event().actorId, event().actorType].find(Boolean)}
                    </Text>
                    <Each of={detailLabels(event())} key={(label) => label}>
                      {(label) => <Text class="text-[13px] text-muted-foreground">{label()}</Text>}
                    </Each>
                  </View>
                  <Text class="text-[13px] text-muted-foreground">{new Date(event().createdAt).toLocaleString(locale())}</Text>
                </View>
              </View>
            )}
          </Each>
        </View>
      </If>
      <If when={nextCursor()}>
        <View class="items-start">
          <TextButton label="Load more" onPress={() => needsServer("Load more")} />
        </View>
      </If>
    </View>
  );
}
