import "./answer-gate";
import { mount, resource, signal, Text, View } from "nsh";
import { Decode, VoiceDecoder } from "pairidaeza/native";
import { loadSessionToken, RequestError, saving, send, signOutSession } from "../src/lib/auth";
import { mockDocument } from "../src/lib/fixtures";
import { failureText, FailureNote } from "../src/components/FailureNote";
import { TextButton } from "../src/components/TextButton";

// The transport on the real `voice` mock document, through one string field (`serverUrl`) and one string-array field (`connected`).
const voice = mockDocument("voice", (text) => VoiceDecoder.decode(text));
const value = signal("");
const items = signal<readonly string[]>([]);

function App() {
  const workspace = resource(async ({ signal: abort }) => {
    if (!(await loadSessionToken())) return null;
    const response = await send("/api/v1/data/bootstrap", "GET", undefined, abort);
    if (response.status === 401) return null;
    if (!response.ok) throw new RequestError("http", response.status);
    const bootstrap = Decode.bootstrap(await response.text());
    if (voice.load(bootstrap.user.id, bootstrap.documents.voice)) {
      value.set(bootstrap.documents.voice.state.serverUrl);
      items.set(bootstrap.documents.voice.state.connected);
    }
    return bootstrap;
  });
  const valueFailure = signal<string | null>(null);
  const addFailure = signal<string | null>(null);
  const adding = signal(false);

  // Bumped by Sign out, as the app's stores compare `sessionUser()` with a write's owner: an answer from before it changes nothing.
  let session = 0;

  // A reversible setting: it shows at once and goes back only if its own save fails while it is still the latest choice.
  let latest = 0;
  async function setValue(next: string) {
    const before = value();
    const mine = ++latest;
    const owner = session;
    value.set(next);
    valueFailure.set(null);
    try {
      await voice.patch(() => ({ serverUrl: value() }));
    } catch (error) {
      if (owner !== session) return;
      if (mine === latest) value.set(before);
      valueFailure.set(failureText(error));
    }
  }

  async function signOut() {
    session += 1;
    value.set("");
    items.set([]);
    valueFailure.set(null);
    addFailure.set(null);
    await signOutSession();
  }

  // A create: nothing shows until the server confirmed it.
  async function addItem() {
    adding.set(true);
    addFailure.set(null);
    let connected: readonly string[] = [];
    try {
      await voice.patch(() => ({ connected: (connected = items().includes("added") ? items() : [...items(), "added"]) as string[] }));
      items.set(connected);
    } catch (error) {
      addFailure.set(failureText(error));
    } finally {
      adding.set(false);
    }
  }

  return (
    <View>
      <Text>{workspace.state() === "ready" ? "ready" : workspace.state()}</Text>
      <Text>{`Value: ${value()}`}</Text>
      <Text>{`Items: ${items().join(",")}`}</Text>
      <Text>{saving() ? "Saving" : "Saved"}</Text>
      <TextButton label="First" onPress={() => void setValue("first")} />
      <TextButton label="Second" onPress={() => void setValue("second")} />
      <TextButton label="Third" onPress={() => void setValue("third")} />
      <TextButton label="Add item" busyLabel="Adding…" loading={adding()} onPress={() => void addItem()} />
      <TextButton label="Refresh" onPress={workspace.refetch} />
      <TextButton label="Sign out" onPress={() => void signOut()} />
      <FailureNote message={valueFailure()} onDismiss={() => valueFailure.set(null)} />
      <FailureNote message={addFailure()} onDismiss={() => addFailure.set(null)} onRetry={() => void addItem()} />
    </View>
  );
}
mount(App);
