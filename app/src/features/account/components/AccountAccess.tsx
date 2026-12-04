import { signal, Text, View } from "nsh";
import { Field } from "../../../components/Field";
import { Input } from "../../../components/Input";
import { needsServer } from "../../../components/needsServer";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";

/** What the account's sign-in offers (rakazo's `AccountSecurity`, packages/contracts/src/account/auth.ts:95-105). */
export interface AccountSecurity {
  hasPassword: boolean;
  passwordChangeEnabled?: boolean;
  freshOidcAuth: boolean;
  ssoLinked: boolean;
  linkedProviderIds?: string[];
  emailDeletion: boolean;
  sso: { name: string } | null;
}

/** A way to sign in (rakazo's `SignInProvider`). */
export interface SignInProvider {
  id: string;
  name: string;
}

/**
 * The account's security, as the sign-in provider reports it. This build has no server to ask, so it holds rakazo's `legacyAccountSecurity`
 * (packages/contracts/src/account/auth.ts:114-121): a credential account with password-protected deletion.
 */
export const accountSecurity = signal<AccountSecurity | null>({
  hasPassword: true,
  passwordChangeEnabled: true,
  freshOidcAuth: false,
  ssoLinked: false,
  emailDeletion: false,
  sso: null,
});

/** Only organization SSO supports verifiable fresh authentication (rakazo's `identityConfirmationProviders`). */
const identityConfirmationProviders = (security: AccountSecurity): SignInProvider[] =>
  security.sso && security.ssoLinked ? [{ id: "oidc", name: security.sso.name }] : [];

const open = signal(false);
const password = signal("");
const code = signal("");
const sent = signal(false);

/** Confirms it's the account owner, then deletes the account (rakazo's `DeleteAccountForm`). */
const deleteBlocked = () => {
  const security = accountSecurity();
  return !security || (security.hasPassword && !password()) || (!security.hasPassword && !security.freshOidcAuth && !code().trim());
};

function DeleteAccountForm() {
  return (
    <If when={open()}>
      <View class="mt-3 gap-3">
        <Text class="text-foreground">This permanently deletes your account and data.</Text>
        <If when={accountSecurity()} else={<TextButton label="Retry" onPress={() => needsServer("Retry")} />}>
          {(security) => (
            <If
              when={security().hasPassword}
              else={
                <>
                  <Each of={identityConfirmationProviders(security())} key={(provider) => provider.id}>
                    {() => <TextButton label="Sign in again" onPress={() => needsServer("Sign in again")} />}
                  </Each>
                  <If when={security().emailDeletion}>
                    <TextButton
                      label="Send deletion code"
                      onPress={() => {
                        needsServer("Send deletion code");
                        sent.set(true);
                      }}
                    />
                  </If>
                  <If when={sent()}>
                    <View class="gap-2">
                      <Field label="Deletion code">
                        <Input autoComplete="one-time-code" value={code()} onChange={({ value }) => code.set(value)} />
                      </Field>
                    </View>
                  </If>
                </>
              }
            >
              <View class="gap-2">
                <Field label="Current password">
                  <Input masked autoComplete="current-password" value={password()} onChange={({ value }) => password.set(value)} />
                </Field>
              </View>
            </If>
          )}
        </If>
        <View class="items-start">
          <TextButton
            label="Delete account"
            variant="destructive"
            disabled={deleteBlocked()}
            onPress={() => needsServer("Delete account")}
          />
        </View>
      </View>
    </If>
  );
}

/** The account's deletion (rakazo's `AccountAccess`). */
export function AccountAccess(props: { first?: boolean }) {
  return (
    <SettingsNodeRow
      first={props.first}
      label={<Text class="text-foreground">Delete account</Text>}
      control={<TextButton label="Delete" variant="danger" onPress={() => open.update((value) => !value)} />}
    >
      <DeleteAccountForm />
    </SettingsNodeRow>
  );
}

/** Links an identity provider to an account that signed up another way (rakazo's `LinkSsoRow`). */
export function LinkSsoRow(props: { provider?: SignInProvider; first?: boolean }) {
  const provider = () => props.provider ?? { id: "oidc", name: "SSO" };
  return (
    <SettingsNodeRow
      first={props.first}
      label={<Text class="text-foreground">{provider().name}</Text>}
      control={<TextButton label={`Link ${provider().name}`} variant="secondary" onPress={() => needsServer(`Link ${provider().name}`)} />}
    />
  );
}
