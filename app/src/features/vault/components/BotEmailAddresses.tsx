import { Text, View } from "nsh";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { SectionHeading } from "../../../components/SectionHeading";
import { useCopyText } from "../../../components/useCopyText";
import type { BotEmail } from "../vaultModel";

function BotEmailRow(props: { email: BotEmail; first: boolean }) {
  const { copied, copy } = useCopyText();
  return (
    <View class={`flex-row items-center gap-3 px-3.5 py-2.5 ${props.first ? "" : "border-t border-border"}`}>
      <View class="size-8 shrink-0 items-center justify-center rounded-lg bg-muted">
        <Icon name="mail" size={16} tone="muted-foreground" />
      </View>
      <View class="min-w-0 flex-1">
        <Text class="truncate text-sm font-medium text-foreground">{props.email.botName}</Text>
        <Text class="truncate font-mono text-xs text-muted-foreground">{props.email.address}</Text>
      </View>
      <IconButton
        small
        icon={copied() ? "check" : "copy"}
        label={copied() ? "Copied" : `Copy ${props.email.address}`}
        onPress={() => void copy(props.email.address)}
      />
    </View>
  );
}

/** The addresses the bots use to sign up and receive mail, beside the logins they use (rakazo `BotEmailAddresses`). */
export function BotEmailAddresses(props: { emails: BotEmail[] }) {
  return (
    <If when={props.emails.length > 0}>
      <View class="pt-2">
        <SectionHeading variant="label" class="mb-2">
          Bot email addresses
        </SectionHeading>
        <View class="overflow-hidden rounded-xl bg-muted/50">
          <Each of={props.emails} key={(email) => email.botId}>
            {(email, index) => <BotEmailRow email={email()} first={index() === 0} />}
          </Each>
        </View>
      </View>
    </If>
  );
}
