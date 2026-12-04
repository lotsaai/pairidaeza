import { settingsSections } from "../settings";
import { VaultSettings } from "./pages/Vault";

settingsSections.add("vault", [
  { id: "vault", order: 40, label: "Vault", icon: "key-round", description: "Logins and keys your bots can use.", page: VaultSettings },
]);
