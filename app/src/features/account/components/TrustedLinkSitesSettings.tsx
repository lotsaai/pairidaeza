import { signal, Text } from "nsh";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";

/** Sites the user chose to always open from chat links. The server holds the list; this build has none to read, so it starts empty. */
const sites = signal<string[]>([]);

/** Sites the user chose to always open from chat links; shown only once there is one (rakazo's `TrustedLinkSitesSettings`). */
export function TrustedLinkSitesSettings() {
  return (
    <If when={sites().length > 0}>
      <SettingsGroup title="Trusted sites">
        <Each of={sites()} key={(site) => site}>
          {(site, index) => (
            <SettingsNodeRow
              first={index() === 0}
              label={<Text class="text-foreground">{site()}</Text>}
              control={
                <TextButton
                  label="Remove"
                  variant="ghost"
                  accessibilityLabel={`Remove ${site()}`}
                  onPress={() => sites.update((all) => all.filter((s) => s !== site()))}
                />
              }
            />
          )}
        </Each>
      </SettingsGroup>
    </If>
  );
}
