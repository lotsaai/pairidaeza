import { openUrl, Picker, signal, Text } from "nsh";
import { AccountDecoder } from "pairidaeza/native";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { apiUrl } from "../../../lib/auth";
import { refreshWorkspace } from "../organizations";
import { answer, errorText } from "../../../lib/requests";

/** Export and import of the account's data as a zip (rakazo's `AccountDataSettings`,
 * apps/web/src/components/settings/AccountDataSettings.tsx:12-155). */
export function AccountDataSettings() {
  const pending = signal<"export" | "import" | null>(null);

  async function run(action: "export" | "import", work: () => Promise<boolean>) {
    if (pending()) return;
    pending.set(action);
    try {
      if (await work()) toast("Imported");
    } catch (error) {
      toast(errorText(error, "Could not continue"));
    } finally {
      pending.set(null);
    }
  }

  // A download in the browser, not a fetch, so the browser saves the archive itself; the one-time token stands for the sign-in.
  const exportData = async () => {
    const { token } = AccountDecoder.exportToken(await answer("/api/v1/me/export-token", "POST"));
    await openUrl(apiUrl(`/api/v1/me/export?token=${encodeURIComponent(token)}`));
    return false;
  };

  const importData = async () => {
    const [picked] = await Picker.pickFiles({ filters: [{ name: "Zip", extensions: ["zip"] }] });
    if (!picked?.file) return false;
    AccountDecoder.importResult(await answer("/api/v1/me/import", "POST", picked.file));
    // The import worked; the new spaces show once the workspace is read again.
    refreshWorkspace();
    return true;
  };

  return (
    <SettingsNodeRow
      first
      label={<Text class="text-foreground">Your data</Text>}
      control={
        <>
          <TextButton
            label="Export"
            accessibilityLabel="Export data"
            variant="secondary"
            disabled={pending() !== null}
            loading={pending() === "export"}
            onPress={() => void run("export", exportData)}
          />
          <TextButton
            label="Import"
            accessibilityLabel="Import data"
            variant="secondary"
            disabled={pending() !== null}
            loading={pending() === "import"}
            onPress={() => void run("import", importData)}
          />
        </>
      }
    />
  );
}
