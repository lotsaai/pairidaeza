import { resource, signal, Text } from "nsh";
import { AccountDecoder } from "pairidaeza/native";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { answer, errorText } from "../../../lib/requests";

/** Sites the user chose to always open from chat links; shown only once there is one (rakazo's `TrustedLinkSitesSettings`,
 * apps/web/src/components/settings/TrustedLinkSitesSettings.tsx:9-50). */
export function TrustedLinkSitesSettings() {
  const sites = resource(async ({ signal: abort }) =>
    AccountDecoder.trustedSites(await answer("/api/v1/me/trusted-sites", "GET", undefined, abort)),
  );
  const removing = signal(false);
  async function remove(site: string) {
    removing.set(true);
    try {
      await answer(`/api/v1/me/trusted-sites/${encodeURIComponent(site)}`, "DELETE");
      sites.refetch();
    } catch (error) {
      toast(errorText(error, "Could not continue"));
    } finally {
      removing.set(false);
    }
  }
  return (
    <If when={(sites() ?? []).length > 0}>
      <SettingsGroup title="Trusted sites">
        <Each of={sites() ?? []} key={(site) => site}>
          {(site, index) => (
            <SettingsNodeRow
              first={index() === 0}
              label={<Text class="text-foreground">{site()}</Text>}
              control={
                <TextButton
                  label="Remove"
                  variant="ghost"
                  accessibilityLabel={`Remove ${site()}`}
                  disabled={removing()}
                  onPress={() => void remove(site())}
                />
              }
            />
          )}
        </Each>
      </SettingsGroup>
    </If>
  );
}
