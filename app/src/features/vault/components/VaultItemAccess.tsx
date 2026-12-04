import { Text, View } from "nsh";
import { allBots } from "../../bots";
import { AgentAccessControl } from "./AgentAccessControl";
import { Segmented } from "../../../components/Segmented";
import { type AgentAccess, vaultAccessControls, type VaultKind, type VaultPolicy, vaultPolicyLabels } from "../vaultModel";

// Bots come from the store's list (rakazo `useVaultBots`): it holds no archived bots, so a choice of one is not shown and
// the picker waits (`vaultAccessControls`) until every chosen bot is listed.

/** The Bots row of an item's editor: its policy, which bots may use it, and the note under them (rakazo `VaultItemAccess`). */
export function VaultItemAccess(props: {
  kind: VaultKind;
  policy: VaultPolicy;
  /** Which bots may use it; left out when the server, or this Space, can't limit an item to chosen bots. */
  access?: AgentAccess;
  /** Said under the bots when only some may use it, or when this Space's can't be chosen. */
  note?: string;
  disabled?: boolean;
  onChange: (next: VaultPolicy) => void;
  onAccessChange: (next: AgentAccess) => void;
}) {
  const controls = () =>
    vaultAccessControls({ kind: props.kind, policy: props.policy, access: props.access, bots: allBots(), note: props.note });
  return (
    <If when={controls().policies.length > 0 || controls().picker || controls().note}>
      <View class="flex-row flex-wrap items-center gap-2" testID="vault-item-access">
        <Text class="text-[13px] text-muted-foreground">Bots</Text>
        <If when={controls().policies.length > 0}>
          <Segmented
            options={controls().policies.map((option) => ({ value: option, label: vaultPolicyLabels[option] }))}
            value={props.policy}
            disabled={props.disabled}
            onChange={props.onChange}
          />
        </If>
        <If when={controls().picker ? props.access : undefined}>
          {(access) => (
            <AgentAccessControl bots={allBots()} access={access()} disabled={props.disabled} withOneBot onChange={props.onAccessChange} />
          )}
        </If>
        <If when={controls().note}>{(note) => <Text class="w-full text-[13px] text-muted-foreground">{note()}</Text>}</If>
      </View>
    </If>
  );
}
