import { locale, openUrl, signal, Text, View } from "nsh";
import { type AuditEvent, AccountDecoder, OrganizationDecoder } from "pairidaeza/native";
import { apiUrl } from "../../../lib/auth";
import { answer, errorText } from "../../../lib/requests";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";

/** Events one read asks for (AuditLog.tsx:12). */
const PAGE_SIZE = 50;

/** Metadata keys that name what changed or what was decided (rakazo's `IDENTIFYING_KEYS`, AuditLog.tsx:15). */
const IDENTIFYING_KEYS = ["connectorId", "connectionId", "provider", "serverId", "id", "botId", "name", "decision"];

function detailLabels(event: AuditEvent): string[] {
  const target = [event.targetLabel, event.targetId, event.targetType].find(Boolean);
  const labels = [target, ...IDENTIFYING_KEYS.map((key) => event.metadata[key])].filter(
    (value): value is string => typeof value === "string" && value.length > 0,
  );
  return [...new Set(labels)];
}

/** The events read so far, newest first; null until the first page answers. */
const events = signal<AuditEvent[] | null>(null);
/** The cursor of the next page, null on the last. */
const nextCursor = signal<string | null>(null);
const loadError = signal<string | null>(null);
const loadingMore = signal(false);
const exporting = signal(false);
const exportError = signal<string | null>(null);
/** Counts reads: only the newest may land. */
let latestRead = 0;

const logPath = (organizationId: string) => `/api/v1/orgs/${encodeURIComponent(organizationId)}/audit-events`;

async function readPage(organizationId: string, cursor: string | null) {
  const read = ++latestRead;
  const query = `?limit=${PAGE_SIZE}${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ""}`;
  try {
    const page = OrganizationDecoder.auditEvents(await answer(`${logPath(organizationId)}${query}`));
    if (read !== latestRead) return;
    events.set(cursor ? [...(events() ?? []), ...page.events] : page.events);
    nextCursor.set(page.nextCursor ?? null);
    loadError.set(null);
  } catch (error) {
    if (read === latestRead) loadError.set(errorText(error, "Could not load the log."));
  }
}

/** A download in the browser, not a fetch, so the browser saves the file itself; the one-time token stands for the sign-in. */
async function download(organizationId: string) {
  exporting.set(true);
  exportError.set(null);
  try {
    const { token } = AccountDecoder.exportToken(await answer(`${logPath(organizationId)}/export-token`, "POST"));
    await openUrl(apiUrl(`/api/v1/audit-events/export?token=${encodeURIComponent(token)}`));
  } catch (error) {
    exportError.set(errorText(error, "Could not export the log."));
    // A refused export may mean access was removed: reading the log again tells that reader.
    void readPage(organizationId, null);
  } finally {
    exporting.set(false);
  }
}

/**
 * The organization's activity log, newest first, on its own page (rakazo's `AuditLog`, apps/web/src/components/audit/AuditLog.tsx).
 * The server decides whose events it holds: everyone's for owners and admins, the reader's own for other members.
 */
export function AuditLog(props: { organizationId: string; onBack: () => void }) {
  // Events are not kept once the page closes, so a reader whose access was removed meanwhile stops seeing them.
  events.set(null);
  nextCursor.set(null);
  loadError.set(null);
  exportError.set(null);
  void readPage(props.organizationId, null);
  return (
    <View class="gap-4" testID="audit-log">
      <SettingsPageHeader
        title="Activity log"
        onBack={props.onBack}
        trailing={
          <TextButton
            label="Export"
            disabled={exporting() || events() === null || loadError() !== null}
            onPress={() => void download(props.organizationId)}
          />
        }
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
        <View class="overflow-hidden rounded-xl border border-border" accessibilityLabel="Activity log">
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
        {(cursor) => (
          <View class="items-start">
            <TextButton
              label="Load more"
              disabled={loadingMore()}
              onPress={() => {
                loadingMore.set(true);
                void readPage(props.organizationId, cursor()).finally(() => loadingMore.set(false));
              }}
            />
          </View>
        )}
      </If>
    </View>
  );
}
