// The account above the settings list on phones.
import { Text, View } from "nsh";
import { AccountAvatar } from "../../../components/AccountAvatar";
import { currentAccount } from "../state";

export function AccountSettingsHeader() {
  return (
    <View class="flex-row items-center gap-3 px-1">
      <AccountAvatar name={currentAccount().name} picture={currentAccount().picture} size={44} />
      <View class="flex-1 gap-0.5">
        <Text class="font-medium text-foreground">{currentAccount().name}</Text>
        <Text class="text-sm text-muted-foreground">{currentAccount().email}</Text>
      </View>
    </View>
  );
}
