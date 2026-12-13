import { computed, signal, Text, View } from "nsh";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";
import type { VaultItem } from "../vaultModel";
import {
  newVaultImportRows,
  type VaultCsv,
  vaultImportBotsNote,
  vaultImportCounts,
  vaultImportFileProblems,
  vaultImportLabels,
  type VaultImportPlan,
  vaultImportProblemLines,
  vaultImportProblems,
  type VaultImportResult,
  type VaultImportRow,
} from "../vaultImport";

/** The review of a CSV export read on this device, then what the import saved (rakazo `VaultImportPage`). */
export function VaultImportPage(props: {
  csv: VaultCsv;
  saved: readonly VaultItem[];
  onImport: (rows: VaultImportRow[]) => Promise<VaultImportResult>;
  failureText: <T>(error: T) => string;
  onBack: () => void;
}) {
  // Planned against the list as it is, and kept as sent: the list then refreshes with the imported logins.
  // After a failure it plans again, as some may have been saved.
  const sent = signal<VaultImportPlan | undefined>(undefined);
  const plan = computed((): VaultImportPlan | null => {
    const csv = props.csv;
    return sent() ?? ("rows" in csv ? newVaultImportRows(csv.rows, props.saved, csv.lines) : null);
  });
  const busy = signal(false);
  const error = signal<string | null>(null);
  const result = signal<VaultImportResult | undefined>(undefined);

  const fileProblem = () => {
    const csv = props.csv;
    return "error" in csv ? vaultImportFileProblems[csv.error] : undefined;
  };
  const problems = () => {
    const csv = props.csv;
    const current = plan();
    return vaultImportProblemLines("rows" in csv && current ? vaultImportProblems(csv.problems, current, result()) : []);
  };
  const counts = () => {
    const csv = props.csv;
    const current = plan();
    return "rows" in csv && current ? vaultImportCounts(csv.skipped, current, result()) : [];
  };

  async function save() {
    const current = plan();
    if (!current) return;
    busy.set(true);
    error.set(null);
    sent.set(current);
    try {
      result.set(await props.onImport(current.rows));
    } catch (caught) {
      sent.set(undefined);
      error.set(props.failureText(caught));
    } finally {
      busy.set(false);
    }
  }

  return (
    <View class="gap-4" testID="vault-import-page">
      <SettingsPageHeader title="Import CSV" onBack={() => !busy() && props.onBack()} />
      <If
        when={fileProblem()}
        else={
          <If when={plan()}>
            <View class="overflow-hidden rounded-xl bg-muted/50">
              <Each of={counts()} key={([kind]) => kind}>
                {(entry, index) => (
                  <View
                    class={`flex-row justify-between px-3.5 py-2.5 ${index() === 0 ? "" : "border-t border-border"}`}
                    testID="vault-import-count"
                  >
                    <Text class="text-sm text-foreground">{vaultImportLabels[entry()[0]]}</Text>
                    <Text class="text-sm tabular-nums text-muted-foreground">{String(entry()[1])}</Text>
                  </View>
                )}
              </Each>
            </View>
          </If>
        }
      >
        {(problem) => <Text class="text-[13px] text-destructive">{problem()}</Text>}
      </If>
      <If when={problems().length > 0}>
        <View class="gap-1" testID="vault-import-problems">
          <Each of={problems()} key={(problem) => problem}>
            {(problem) => <Text class="text-[13px] text-muted-foreground">{problem()}</Text>}
          </Each>
        </View>
      </If>
      <If
        when={result()}
        else={
          <If when={(plan()?.rows.length ?? 0) > 0}>
            <Text class="text-[13px] text-muted-foreground">{vaultImportBotsNote}</Text>
          </If>
        }
      >
        <Text class="text-[13px] text-muted-foreground">Delete the exported file now. It holds your passwords unencrypted.</Text>
      </If>
      <If when={error()}>
        {(message) => (
          <Text role="alert" class="text-[13px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <View class="flex-row justify-end">
        <If
          when={result() || !plan()}
          else={
            <TextButton
              label="Import"
              variant="primary"
              disabled={busy() || (plan()?.rows.length ?? 0) === 0}
              onPress={() => void save()}
            />
          }
        >
          <TextButton label="Done" variant="primary" onPress={props.onBack} />
        </If>
      </View>
    </View>
  );
}
