import { signal } from "nsh";
import { CommandMenu } from "../../../components/CommandMenu";
import { Icon } from "../../../components/Icon";
import { Popover } from "../../../components/Popover";
import { TextButton } from "../../../components/TextButton";

/** A built-in tool a person can add a rule for (rakazo `ApprovalRuleChoice`). */
export type ApprovalRuleChoice = { matchKind: "tool"; matchValue: string; label: string };

const key = (choice: ApprovalRuleChoice) => `${choice.matchKind}:${choice.matchValue}`;

/** A searchable list of the tools a rule can name, so nobody types a tool's name (rakazo `AddRulePicker`). */
export function AddRulePicker(props: { choices: ApprovalRuleChoice[]; disabled: boolean; onPick: (choice: ApprovalRuleChoice) => void }) {
  const open = signal(false);
  const query = signal("");
  return (
    <Popover
      open={open()}
      onOpenChange={({ open: next }) => {
        open.set(next);
        if (!next) query.set("");
      }}
      align="end"
      flush
      popupClass="w-72 gap-0"
      trigger={<TextButton label="Add rule" icon="plus" variant="secondary" disabled={props.disabled} />}
    >
      <CommandMenu
        items={props.choices.map((choice) => ({ id: key(choice), label: choice.label, keywords: [choice.matchValue] }))}
        query={query()}
        onQueryChange={(event) => query.set(event.query)}
        autoFocus
        placeholder="Search"
        searchAccessibilityLabel="Search tools"
        accessibilityLabel="Tools"
        searchPrefix={<Icon name="search" size={16} tone="muted-foreground" />}
        onSelect={({ id }) => {
          const choice = props.choices.find((candidate) => key(candidate) === id);
          open.set(false);
          query.set("");
          if (choice) props.onPick(choice);
        }}
        onCancel={() => open.set(false)}
        emptyLabel="No matches"
      />
    </Popover>
  );
}
