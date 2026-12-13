// The form for one vault item in Settings' own panel, in place of the list (rakazo `VaultItemEditorPage` and its `EditorForm`).
// The chat card's `ask` mode and the dialog form belong to chat, not to Settings → Vault.
import { batch, effect, type JSX, signal, Text, View } from "nsh";
import { Input } from "../../../components/Input";
import { LoginFieldsInput } from "./LoginFieldsInput";
import { SelectField } from "../../../components/SelectField";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";
import { VaultItemAccess } from "./VaultItemAccess";
import {
  type AgentAccess,
  type BillingContact,
  cardBrand,
  type CardSecret,
  cardSecret,
  commandVariableName,
  commandVariableProblem,
  type ContactField,
  contactSecret,
  isBotSecretName,
  type LoginFieldInput,
  parseCardExpiry,
  VAULT_ALSO_ON_LIMIT,
  type VaultAuth,
  type VaultEditorInitial,
  type VaultEditorResult,
  type VaultKind,
  vaultLoginSave,
  type VaultPolicy,
} from "../vaultModel";

type ApiAuthType = "bearer" | "header" | "basic";
type ContactInput = Record<ContactField, string>;

const EMPTY_CONTACT: ContactInput = {
  name: "",
  line1: "",
  line2: "",
  city: "",
  region: "",
  postalCode: "",
  country: "",
  phone: "",
  email: "",
};

const digitsOf = (text: string, max: number) => text.replace(/\D/gu, "").slice(0, max);
/** Card digits in groups of four, as printed on most cards. */
const groupedCardNumber = (digits: string) => digits.replace(/(\d{4})(?=\d)/gu, "$1 ");
const expiryText = (card: Pick<CardSecret, "expMonth" | "expYear">) =>
  `${String(card.expMonth).padStart(2, "0")}/${String(card.expYear % 100).padStart(2, "0")}`;

/** A label over its field (rakazo `FormField`). */
function FormField(props: { label: string; class?: string; children: JSX.Element }) {
  return (
    <View class={`min-w-0 gap-1.5 ${props.class ?? ""}`}>
      <Text class="text-[13px] text-muted-foreground">{props.label}</Text>
      {props.children}
    </View>
  );
}

/** An error line under its field, drawn up against it. */
function FieldError(props: { children: string }) {
  return <Text class="-mt-2 text-xs text-destructive">{props.children}</Text>;
}

type TextFieldProps = {
  label: string;
  value: string;
  onChange: (value: string) => void;
  busy: boolean;
  placeholder?: string;
  readonly?: boolean;
  masked?: boolean;
  numeric?: boolean;
  autoComplete?: "off" | "new-password" | "cc-number" | "cc-exp" | "cc-csc" | "cc-name" | "email" | "tel";
  keyboardType?: "email-address" | "phone-pad";
  maxLength?: number;
  mono?: boolean;
  class?: string;
  testID?: string;
};

/** A text field of the form: it locks while a save runs, even when it is otherwise editable. */
function TextField(props: TextFieldProps) {
  return (
    <FormField label={props.label} class={props.class}>
      <Input
        variant={props.mono ? "code" : "field"}
        accessibilityLabel={props.label}
        testID={props.testID}
        value={props.value}
        placeholder={props.placeholder}
        masked={props.masked}
        keyboardType={props.numeric ? "numeric" : props.keyboardType}
        autoComplete={props.autoComplete ?? "off"}
        autoCorrect={false}
        autoCapitalize="none"
        maxLength={props.maxLength}
        readonly={props.busy || props.readonly}
        onChange={({ value }) => props.onChange(value)}
      />
    </FormField>
  );
}

export function VaultItemEditorPage(props: {
  kind: VaultKind;
  mode: "new" | "edit";
  heading: string;
  initial?: VaultEditorInitial;
  /** Saved contacts a card can bill to; none hides the choice. */
  contacts?: BillingContact[];
  onBack: () => void;
  onSave: (result: VaultEditorResult) => Promise<void>;
  /** The message for a failed save, from why it failed. */
  failureText: <T>(error: T) => string;
}) {
  // What the form starts with is read once; the bots offered may arrive later (below).
  const initial = props.initial;
  const kind = props.kind;
  const editing = props.mode === "edit";
  const title = signal(initial?.title ?? "");
  const note = signal(initial?.note ?? "");
  const noteShown = signal(Boolean(initial?.note));
  const policy = signal<VaultPolicy>(initial?.policy ?? "allow");
  const access = signal<AgentAccess | undefined>(initial?.access);
  // Bots offered only once known take the saved choice then; withdrawn, nothing is sent.
  let offered = initial?.access;
  effect(() => {
    const next = props.initial?.access;
    if (next !== offered) {
      offered = next;
      access.set(next);
    }
  });
  const origin = signal(initial?.origin ?? "");
  const savedAlsoOn = initial?.alsoOn?.join(", ") ?? "";
  const alsoOn = signal(savedAlsoOn);
  const otp = signal(initial?.otp ?? "");
  const otpShown = signal(Boolean(initial?.otp));
  const alsoOnShown = signal(Boolean(savedAlsoOn));
  const login = signal<LoginFieldInput[]>(
    initial?.loginFields?.map((field) => ({ ...field })) ?? [
      { label: "Username", value: "", hidden: false },
      { label: "Password", value: "", hidden: true },
    ],
  );
  const cardNumber = signal(initial?.card?.number ?? "");
  const expiry = signal(initial?.card ? expiryText(initial.card) : "");
  const cvc = signal(initial?.card?.cvc ?? "");
  const cardName = signal(initial?.card?.name ?? "");
  // A billing contact removed since the card was saved reads as none, so a save drops it.
  const billing = signal(
    (() => {
      const saved = initial?.card?.billing ?? "";
      return props.contacts?.some((contact) => contact.name === saved) ? saved : "";
    })(),
  );
  const contact = signal<ContactInput>({
    ...EMPTY_CONTACT,
    ...Object.fromEntries(Object.entries(initial?.contact ?? {}).filter(([, value]) => value !== undefined)),
  });
  const initialAuth = initial?.auth;
  const apiType = signal<ApiAuthType>(initialAuth?.type === "header" || initialAuth?.type === "basic" ? initialAuth.type : "bearer");
  const headerName = signal(initialAuth?.type === "header" ? initialAuth.name : "");
  const basicUsername = signal(initialAuth?.type === "basic" ? initialAuth.username : "");
  const variable = signal(kind === "variable" && initial?.name ? commandVariableName(initial.name) : "");
  const value = signal("");
  const busy = signal(false);
  const error = signal<string | null>(null);

  function clearProtected() {
    batch(() => {
      login.update((fields) => fields.map((field) => ({ ...field, value: "" })));
      otp.set("");
      cardNumber.set("");
      cvc.set("");
      value.set("");
    });
  }

  const cardDigits = () => digitsOf(cardNumber(), 19);
  const brand = () => (cardDigits() ? cardBrand(cardDigits()) : "Card");
  const card = () => {
    const parsed = parseCardExpiry(expiry());
    return cardSecret({
      number: cardDigits(),
      expMonth: parsed?.expMonth ?? 0,
      expYear: parsed?.expYear ?? 0,
      cvc: cvc(),
      name: cardName(),
      billing: billing(),
    });
  };
  const contactValue = () => contactSecret(contact());
  const variableHandle = () => variable().trim().toLowerCase();
  const variableValid = () => isBotSecretName(variableHandle());
  const exported = () => (variableValid() ? commandVariableName(variableHandle()) : null);
  const reserved = () => {
    const name = exported();
    return name ? commandVariableProblem(name) : undefined;
  };
  const commandVariable = () => (exported() ? `$${exported()}` : null);
  // An edit keeps the saved value of a key or variable when its field is left empty.
  const valueReady = () => value().length > 0 || editing;
  // The same rules as the mobile editor's.
  const loginSave = () => vaultLoginSave({ fields: login(), otp: otp(), savedOtp: initial?.otp ?? "", alsoOn: alsoOn(), savedAlsoOn });
  const keyUnreadable = () => loginSave().keyUnreadable;
  const otherSites = () => loginSave().sites;

  const ready = () =>
    kind === "login"
      ? origin().trim().length > 0 && loginSave().save !== undefined
      : kind === "card"
        ? card() !== undefined
        : kind === "contact"
          ? contactValue() !== undefined
          : kind === "api_key"
            ? origin().trim().length > 0 &&
              (apiType() !== "header" || headerName().trim().length > 0) &&
              (apiType() !== "basic" || basicUsername().trim().length > 0) &&
              valueReady()
            : variableValid() && !reserved() && valueReady();

  function result(): VaultEditorResult {
    // A title is sent only when it changed: a saved item shows one read from it when it has none of its own.
    const titleChanged = title().trim() !== (initial?.title ?? "");
    const labels = {
      ...(titleChanged ? { title: title().trim() } : {}),
      ...(noteShown() || editing ? { note: note().trim() } : {}),
      ...(policy() !== (initial?.policy ?? "allow") ? { policy: policy() } : {}),
      ...(access() && access() !== initial?.access ? access() : {}),
    };
    const name = initial?.name;
    if (kind === "login") {
      const save = loginSave().save;
      return {
        destination: { name, origin: origin().trim(), auth: { type: "login" } },
        secret: save?.secret,
        ...(save?.alsoOn ? { alsoOn: save.alsoOn } : {}),
        ...labels,
      };
    }
    if (kind === "card") {
      const saved = card();
      return { destination: { name, origin: "", auth: { type: "card" } }, secret: saved ? { card: saved } : undefined, ...labels };
    }
    if (kind === "contact") return { destination: { name, origin: "", auth: { type: "contact" } }, contact: contactValue(), ...labels };
    if (kind === "api_key") {
      const auth: VaultAuth =
        apiType() === "header"
          ? { type: "header", name: headerName().trim() }
          : apiType() === "basic"
            ? { type: "basic", username: basicUsername().trim() }
            : { type: "bearer" };
      return { destination: { name, origin: origin().trim(), auth }, secret: value() ? { value: value() } : undefined, ...labels };
    }
    return {
      destination: { name: name ?? variableHandle(), origin: "", auth: { type: "command" } },
      secret: value() ? { value: value() } : undefined,
      ...labels,
    };
  }

  async function submit() {
    if (busy() || !ready()) return;
    const saving = result();
    const typedKey = otp();
    clearProtected();
    error.set(null);
    busy.set(true);
    try {
      await props.onSave(saving);
      props.onBack();
    } catch (caught) {
      // Kept, so saving again after fixing the password doesn't remove the key.
      otp.set(typedKey);
      error.set(props.failureText(caught));
    } finally {
      busy.set(false);
    }
  }

  const siteField = (placeholder: string) => (
    <TextField
      label="Site"
      value={origin()}
      onChange={(next) => origin.set(next)}
      busy={busy()}
      placeholder={placeholder}
      readonly={editing}
      testID="vault-editor-site"
    />
  );
  const contactField = (field: ContactField, label: string, className?: string) => (
    <TextField
      label={label}
      class={className}
      value={contact()[field]}
      busy={busy()}
      onChange={(next) => contact.update((current) => ({ ...current, [field]: next }))}
      keyboardType={field === "email" ? "email-address" : field === "phone" ? "phone-pad" : undefined}
    />
  );
  const protectedValue = (placeholder?: string) => (
    <TextField
      label="Value"
      testID="vault-editor-value"
      masked
      autoComplete="new-password"
      busy={busy()}
      placeholder={placeholder}
      value={value()}
      onChange={(next) => value.set(next)}
    />
  );

  return (
    <View class="gap-4" testID="vault-editor">
      <SettingsPageHeader title={props.heading} onBack={() => !busy() && props.onBack()} />
      <If
        when={kind === "contact"}
        else={
          <If when={editing}>
            <TextField label="Name" value={title()} onChange={(next) => title.set(next)} busy={busy()} />
          </If>
        }
      >
        <TextField label="Label" value={title()} onChange={(next) => title.set(next)} busy={busy()} placeholder="Home" />
      </If>
      <If when={kind === "login"}>
        {siteField("https://www.example.com")}
        <LoginFieldsInput fields={login()} disabled={busy()} onChange={(next) => login.set(next)} />
        <If when={otpShown()}>
          <TextField
            label="Authenticator key"
            value={otp()}
            onChange={(next) => otp.set(next)}
            busy={busy()}
            masked
            autoComplete="new-password"
          />
        </If>
        <If when={keyUnreadable()}>
          <FieldError>This authenticator key can't be read.</FieldError>
        </If>
        <If when={alsoOnShown()}>
          <TextField
            label="Also on"
            value={alsoOn()}
            onChange={(next) => alsoOn.set(next)}
            busy={busy()}
            placeholder="https://login.example.com"
          />
        </If>
        <If when={otherSites() === "invalid"}>
          <FieldError>Enter each site as an HTTPS address a login can be saved for.</FieldError>
        </If>
        <If when={otherSites() === "too_many"}>
          <FieldError>{`Up to ${VAULT_ALSO_ON_LIMIT} sites.`}</FieldError>
        </If>
        <If when={!(otpShown() && alsoOnShown())}>
          <View class="-ms-4 flex-row gap-4">
            <If when={!otpShown()}>
              <TextButton label="Add an authenticator key" variant="ghost" onPress={() => otpShown.set(true)} />
            </If>
            <If when={!alsoOnShown()}>
              <TextButton label="Add other sites" variant="ghost" onPress={() => alsoOnShown.set(true)} />
            </If>
          </View>
        </If>
      </If>
      <If when={kind === "card"}>
        <FormField label="Card number">
          <View class="relative">
            <Input
              accessibilityLabel="Card number"
              keyboardType="numeric"
              autoComplete="cc-number"
              autoCorrect={false}
              readonly={busy()}
              value={groupedCardNumber(cardDigits())}
              onChange={({ value: next }) => cardNumber.set(digitsOf(next, 19))}
              class="pe-24 font-mono tabular-nums"
            />
            <If when={brand() !== "Card"}>
              <View class="absolute inset-y-0 end-2 justify-center" style={{ pointerEvents: "none" }} testID="vault-card-brand">
                <View class="rounded-full bg-accent px-2 py-0.5">
                  <Text class="text-xs text-muted-foreground">{brand()}</Text>
                </View>
              </View>
            </If>
          </View>
        </FormField>
        <View class="flex-row gap-3">
          <TextField
            label="Expiry"
            class="flex-1"
            value={expiry()}
            busy={busy()}
            numeric
            placeholder="MM/YY"
            autoComplete="cc-exp"
            onChange={(next) => {
              // MM/YY as typed; a pasted MM/YYYY keeps its four-digit year.
              const digits = digitsOf(next, 6);
              expiry.set(digits.length > 2 ? `${digits.slice(0, 2)}/${digits.slice(2)}` : digits);
            }}
          />
          <TextField
            label="Security code"
            class="flex-1"
            value={cvc()}
            busy={busy()}
            numeric
            masked
            autoComplete="cc-csc"
            onChange={(next) => cvc.set(digitsOf(next, 4))}
          />
        </View>
        <TextField label="Name on card" value={cardName()} onChange={(next) => cardName.set(next)} busy={busy()} autoComplete="cc-name" />
        <If when={(props.contacts?.length ?? 0) > 0}>
          <FormField label="Billing address">
            <SelectField
              label="Billing address"
              class="w-full"
              disabled={busy()}
              value={billing()}
              onChange={(next) => billing.set(next)}
              items={[{ value: "", title: "None" }, ...(props.contacts ?? []).map((saved) => ({ value: saved.name, title: saved.title }))]}
            />
          </FormField>
        </If>
      </If>
      <If when={kind === "contact"}>
        {contactField("name", "Full name")}
        {contactField("line1", "Address")}
        {contactField("line2", "Address line 2")}
        {contactField("city", "City")}
        <View class="flex-row gap-3">
          {contactField("region", "State or region", "flex-1")}
          {contactField("postalCode", "ZIP or postal code", "flex-1")}
        </View>
        {contactField("country", "Country")}
        <View class="flex-row gap-3">
          {contactField("phone", "Phone", "flex-1")}
          {contactField("email", "Email", "flex-1")}
        </View>
      </If>
      <If when={kind === "api_key"}>
        {siteField("https://api.example.com")}
        <FormField label="Type">
          <SelectField
            label="Type"
            class="w-full"
            disabled={busy() || editing}
            value={apiType()}
            onChange={(next) => apiType.set(next as ApiAuthType)}
            items={[
              { value: "bearer", title: "Bearer token" },
              { value: "header", title: "Custom header" },
              { value: "basic", title: "Basic auth" },
            ]}
          />
        </FormField>
        <If when={apiType() === "header"}>
          <TextField
            label="Header name"
            value={headerName()}
            onChange={(next) => headerName.set(next)}
            busy={busy()}
            placeholder="X-Api-Key"
            readonly={editing}
          />
        </If>
        <If when={apiType() === "basic"}>
          <TextField
            label="Username"
            value={basicUsername()}
            onChange={(next) => basicUsername.set(next)}
            busy={busy()}
            readonly={editing}
          />
        </If>
        {protectedValue(editing ? "••••••••" : undefined)}
      </If>
      <If when={kind === "variable"}>
        <FormField label="Variable name">
          <Input
            variant="code"
            accessibilityLabel="Variable name"
            testID="vault-editor-variable"
            autoComplete="off"
            autoCorrect={false}
            autoCapitalize="none"
            maxLength={64}
            readonly={busy() || editing}
            placeholder="DEPLOY_TOKEN"
            value={variable()}
            onChange={({ value: next }) => variable.set(next)}
          />
          <If when={commandVariable()}>
            {(name) => (
              <Text
                testID={reserved() ? "vault-editor-variable-error" : "vault-editor-variable-hint"}
                class={`text-xs ${reserved() ? "text-destructive" : "text-muted-foreground"}`}
              >
                {reserved()
                  ? `${name()} is reserved and cannot be used as a command variable. Choose another name.`
                  : `Available to shell commands as ${name()}`}
              </Text>
            )}
          </If>
        </FormField>
        {protectedValue(editing ? "••••••••" : undefined)}
      </If>
      <VaultItemAccess
        kind={kind}
        policy={policy()}
        access={access()}
        note={props.initial?.botsNote}
        disabled={busy()}
        onChange={(next) => policy.set(next)}
        onAccessChange={(next) => access.set(next)}
      />
      <If
        when={noteShown()}
        else={
          <View class="-ms-4 self-start">
            <TextButton label="Add a note" variant="ghost" onPress={() => noteShown.set(true)} />
          </View>
        }
      >
        <TextField label="When to use" value={note()} onChange={(next) => note.set(next)} busy={busy()} maxLength={200} />
      </If>
      <If when={error()}>
        {(message) => (
          <Text role="alert" class="text-[13px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <View class="mt-1 flex-row items-center gap-2">
        <View class="flex-1" />
        <TextButton label="Save" variant="primary" loading={busy()} busyLabel="Saving…" disabled={!ready()} onPress={() => void submit()} />
      </View>
    </View>
  );
}
