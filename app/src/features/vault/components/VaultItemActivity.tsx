import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "../../../components/Icon";
import { formatRelativeTime } from "../../../lib/relativeTime";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { siteHost, type VaultUse } from "../vaultModel";

/** The item's latest use, once there is one, as a row that opens every use on its own page (rakazo `VaultItemActivity`). */
export function VaultItemActivity(props: { uses: VaultUse[]; onOpen: () => void }) {
  return (
    <If when={props.uses[0]}>
      {(latest) => (
        <Button
          testID="vault-item-activity"
          accessibilityLabel={`Used ${formatRelativeTime(latest().at)} by ${latest().botName}`}
          onPress={props.onOpen}
          class="min-h-8 flex-row items-center gap-1 self-start rounded-md hover:bg-accent/50"
        >
          <Text class="text-[13px] text-muted-foreground">{`Used ${formatRelativeTime(latest().at)} by ${latest().botName}`}</Text>
          <Icon name="chevron-right" size={16} tone="muted-foreground" />
        </Button>
      )}
    </If>
  );
}

/** Every use of an item on its own page (rakazo `VaultItemUses`). */
export function VaultItemUses(props: { title: string; uses: VaultUse[]; onBack: () => void }) {
  return (
    <View class="gap-4" testID="vault-item-uses">
      <SettingsPageHeader title={props.title} subtitle="Activity" onBack={props.onBack} />
      <View class="overflow-hidden rounded-xl bg-muted/50">
        <Each of={props.uses.map((use, index) => ({ use, index }))} key={(entry) => `${entry.use.at}-${entry.index}`}>
          {(entry) => (
            <View
              class={`flex-row items-center gap-3 px-3.5 py-2 ${entry().index === 0 ? "" : "border-t border-border"}`}
              testID="vault-item-use"
            >
              <View class="min-w-0 flex-1 flex-row">
                <Text class="truncate text-[13px] text-foreground">{entry().use.botName}</Text>
                <If when={entry().use.chat && entry().use.chat?.title !== entry().use.botName}>
                  <Text class="truncate text-[13px] text-muted-foreground">{` · ${entry().use.chat?.title}`}</Text>
                </If>
              </View>
              <If when={entry().use.site}>
                {(site) => <Text class="truncate text-[13px] text-muted-foreground">{siteHost(site())}</Text>}
              </If>
              <Text class="shrink-0 text-[13px] tabular-nums text-muted-foreground">{formatRelativeTime(entry().use.at)}</Text>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}
