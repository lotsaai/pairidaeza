// Invite friends and Get the mobile app: small dialogs opened from the account menu.
import { Clipboard, openUrl, signal, Text, View } from "nsh";
import { Icon } from "../../../components/Icon";
import type { IconName } from "../../../components/icons";
import { Input } from "../../../components/Input";
import { Modal } from "../../../components/Modal";
import { TextButton } from "../../../components/TextButton";
import { inviteOpen, mobileAppOpen } from "../state";
import { mobileAppUrls, referral } from "../state";

const copied = signal(false);

function Perk(props: { icon: IconName; children: string }) {
  return (
    <View class="flex-row items-center gap-3">
      <Icon name={props.icon} size={20} tone="muted-foreground" />
      <Text class="flex-1 text-popover-foreground">{props.children}</Text>
    </View>
  );
}

export function InviteDialog() {
  const close = () => inviteOpen.set(false);
  const copy = async () => {
    await Clipboard.writeText(referral.url);
    copied.set(true);
  };
  return (
    <Modal
      size="sm"
      class="gap-4"
      title={`Give a friend ${referral.trialWeeks} weeks free`}
      dismissLabel="Close invite"
      onDismiss={close}
      open={inviteOpen()}
      onOpenChange={({ open }) => {
        if (!open) {
          copied.set(false);
          close();
        }
      }}
    >
      <View class="gap-3">
        <Perk icon="sparkles">{`They get ${referral.trialWeeks} weeks free.`}</Perk>
        <Perk icon="clock">You get a free month when they start their trial with a new card.</Perk>
      </View>
      <Input readonly value={referral.url} accessibilityLabel="Invite link" />
      <TextButton variant="primary" icon={copied() ? "check" : "copy"} label={copied() ? "Copied" : "Copy link"} onPress={copy} />
    </Modal>
  );
}

export function MobileAppDialog() {
  const close = () => mobileAppOpen.set(false);
  return (
    <Modal
      size="sm"
      class="gap-4"
      title="Get the mobile app"
      dismissLabel="Close mobile app"
      onDismiss={close}
      open={mobileAppOpen()}
      onOpenChange={({ open }) => !open && close()}
    >
      <Text class="text-sm text-muted-foreground">Your bots, chats and approvals, on your phone.</Text>
      <View class="gap-2">
        <TextButton label="App Store" onPress={() => void openUrl(mobileAppUrls.ios)} />
        <TextButton label="Google Play" onPress={() => void openUrl(mobileAppUrls.android)} />
      </View>
    </Modal>
  );
}
