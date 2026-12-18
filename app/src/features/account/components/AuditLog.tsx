import { batch, locale, openUrl, resource, signal, Text, View } from "nsh";
import { type AuditEvent, AccountDecoder, OrganizationDecoder } from "pairidaeza/native";
import { apiUrl } from "../../../lib/auth";
import { answer, errorText } from "../../../lib/requests";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";

const PAGE_SIZE = 50;

const IDENTIFYING_KEYS = ["connectorId", "connectionId", "provider", "serverId", "id", "botId", "name", "decision"];

function detailLabels(event: AuditEvent): string[] {
  const target = [event.targetLabel, event.targetId, event.targetType].find(Boolean);
  const labels = [target, ...IDENTIFYING_KEYS.map((key) => event.metadata[key])].filter(
    (value): value is string => typeof value === "string" && value.length > 0,
  );
  return [...new Set(labels)];
}

const logPath = (organizationId: string) => `/api/v1/orgs/${encodeURIComponent(organizationId)}/audit-events`;

async function readPage(organizationId: string, cursor: string | null, abort?: AbortSignal) {
  const query = `?limit=${PAGE_SIZE}${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ""}`;
  return OrganizationDecoder.auditEvents(await answer(`${logPath(organizationId)}${query}`, "GET", undefined, abort));
}

export function AuditLog(props: { organizationId: string; onBack: () => void }) {
  const first = resource(
    () => props.organizationId,
    (id, { signal: abort }) => readPage(id, null, abort),
  );
  // The pages after the first, as Load more brought them.
  const older = signal<{ events: AuditEvent[]; nextCursor: string | null } | null>(null);
  const loadingMore = signal(false);
  const moreError = signal<string | null>(null);
  const exporting = signal(false);
  const exportError = signal<string | null>(null);
  const events = () => {
    const page = first();
    return page ? [...page.events, ...(older()?.events ?? [])] : null;
  };
  const nextCursor = () => {
    const later = older();
    return later ? later.nextCursor : (first()?.nextCursor ?? null);
  };
  const loadError = () => {
    const cause = first.error();
    return cause === undefined ? moreError() : errorText(cause, "Could not load the log.");
  };
  async function loadMore(cursor: string) {
    loadingMore.set(true);
    moreError.set(null);
    try {
      const page = await readPage(props.organizationId, cursor);
      older.set({ events: [...(older()?.events ?? []), ...page.events], nextCursor: page.nextCursor ?? null });
    } catch (error) {
      moreError.set(errorText(error, "Could not load the log."));
    } finally {
      loadingMore.set(false);
    }
  }
  async function download() {
    exporting.set(true);
    exportError.set(null);
    try {
      const { token } = AccountDecoder.exportToken(await answer(`${logPath(props.organizationId)}/export-token`, "POST"));
      await openUrl(apiUrl(`/api/v1/audit-events/export?token=${encodeURIComponent(token)}`));
    } catch (error) {
      exportError.set(errorText(error, "Could not export the log."));
      batch(() => {
        older.set(null);
        first.refetch();
      });
    } finally {
      exporting.set(false);
    }
  }
  return (
    <View class="gap-4" testID="audit-log">
      <SettingsPageHeader
        title="Activity log"
        onBack={props.onBack}
        trailing={
          <TextButton label="Export" disabled={exporting() || events() === null || loadError() !== null} onPress={() => void download()} />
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
            <TextButton label="Load more" disabled={loadingMore()} onPress={() => void loadMore(cursor())} />
          </View>
        )}
      </If>
    </View>
  );
}
