import "./answer-gate";
import { mount, resource, signal, Text, View } from "nsh";
import { AccountDecoder, Decode, MemoryDecoder } from "pairidaeza/native";
import { loadSessionToken, RequestError, saving, send, signOutSession } from "../src/lib/auth";
import { answer } from "../src/lib/requests";
import { failureText, FailureNote } from "../src/components/FailureNote";
import { TextButton } from "../src/components/TextButton";

// The client's saves through real routes: a reversible value (the `language` preference), a create (a trusted site), and a save
// with a revision check (the default space's `MEMORY.md`). Reset puts every one back.
const LANGUAGES = { first: "de", second: "fr", third: "es" } as const;
type Choice = keyof typeof LANGUAGES;
const ADDED = "added.example";
const choiceOf = (language: string) => (Object.keys(LANGUAGES) as Choice[]).find((key) => LANGUAGES[key] === language) ?? "";

const value = signal<Choice | "">("");
const items = signal<readonly string[]>([]);
const note = signal<{ space: string; id: string; revision: number; content: string } | null>(null);

function App() {
  let original = "";
  const workspace = resource(async ({ signal: abort }) => {
    if (!(await loadSessionToken())) return null;
    const response = await send("/api/v1/data/bootstrap", "GET", undefined, abort);
    if (response.status === 401) return null;
    if (!response.ok) throw new RequestError("http", response.status);
    const bootstrap = Decode.bootstrap(await response.text());
    value.set(choiceOf(bootstrap.preferences.language));
    items.set(AccountDecoder.trustedSites(await answer("/api/v1/me/trusted-sites", "GET", undefined, abort)));
    const { organizations, spaces } = bootstrap.documents.workspace.state;
    const space = spaces.find((item) => item.organizationId === organizations[0]?.id)?.id ?? "";
    const docs = MemoryDecoder.docs(await answer(`/api/v1/spaces/${space}/memory`, "GET", undefined, abort));
    const index = docs.find((doc) => doc.path === "MEMORY.md");
    if (index) {
      original = index.content;
      note.set({ space, id: index.id, revision: index.revision, content: index.content });
    }
    return bootstrap;
  });
  const valueFailure = signal<string | null>(null);
  const addFailure = signal<string | null>(null);
  const noteFailure = signal<string | null>(null);
  const adding = signal(false);

  // Bumped by Sign out: an answer from before it changes nothing.
  let session = 0;

  // A reversible setting: it shows at once and goes back only if its own save fails while it is still the latest choice. Saves go out
  // one after another, each with the value at its turn.
  let latest = 0;
  let queue: Promise<string | undefined> = Promise.resolve(undefined);
  async function setValue(next: Choice | "") {
    const before = value();
    const mine = ++latest;
    const owner = session;
    value.set(next);
    valueFailure.set(null);
    const run = queue.then(() => {
      const current = value();
      return answer("/api/v1/me/preferences", "PATCH", { language: current ? LANGUAGES[current] : "en" });
    });
    queue = run.catch(() => undefined);
    try {
      await run;
    } catch (error) {
      if (owner !== session) return;
      if (mine === latest) value.set(before);
      valueFailure.set(failureText(error));
    }
  }

  async function refresh() {
    const owner = session;
    const mine = latest;
    const preferences = AccountDecoder.preferences(await answer("/api/v1/me/preferences"));
    // A snapshot that answers after a newer save is ignored.
    if (owner === session && mine === latest) value.set(choiceOf(preferences.language));
  }

  async function signOut() {
    session += 1;
    value.set("");
    items.set([]);
    note.set(null);
    valueFailure.set(null);
    addFailure.set(null);
    await signOutSession();
  }

  // A create: nothing shows until the server confirmed it.
  async function addItem() {
    adding.set(true);
    addFailure.set(null);
    try {
      items.set(AccountDecoder.trustedSites(await answer("/api/v1/me/trusted-sites", "POST", { site: ADDED })));
    } catch (error) {
      addFailure.set(failureText(error));
    } finally {
      adding.set(false);
    }
  }

  // A save from the revision this device read: another device's save since then refuses it, and nothing changes here.
  async function saveNote() {
    const current = note();
    if (!current) return;
    noteFailure.set(null);
    try {
      const saved = MemoryDecoder.doc(
        await answer(`/api/v1/spaces/${current.space}/memory/${current.id}`, "PUT", {
          content: `${original}\nNoted.`,
          expectedRevision: current.revision,
        }),
      );
      note.set({ ...current, revision: saved.revision, content: saved.content });
    } catch (error) {
      noteFailure.set(
        error instanceof RequestError && error.status === 409 ? "This changed on another device. Try again." : failureText(error),
      );
    }
  }

  // Puts back what the journeys changed: the language, the added site, the note's text.
  async function reset() {
    await setValue("");
    if (items().includes(ADDED)) {
      await answer(`/api/v1/me/trusted-sites/${ADDED}`, "DELETE");
      items.set(items().filter((site) => site !== ADDED));
    }
    const current = note();
    if (current) {
      const docs = MemoryDecoder.docs(await answer(`/api/v1/spaces/${current.space}/memory`));
      const index = docs.find((doc) => doc.id === current.id);
      if (index && index.content !== original) {
        const saved = MemoryDecoder.doc(
          await answer(`/api/v1/spaces/${current.space}/memory/${current.id}`, "PUT", {
            content: original,
            expectedRevision: index.revision,
          }),
        );
        note.set({ ...current, revision: saved.revision, content: saved.content });
      }
    }
  }

  return (
    <View>
      <Text>{workspace.state() === "ready" ? "ready" : workspace.state()}</Text>
      <Text>{`Value: ${value()}`}</Text>
      <Text>{`Items: ${items().length ? items().join(",") : "none"}`}</Text>
      <Text>{`Note: ${note() ? (note()?.content.endsWith("Noted.") ? "noted" : "original") : "none"}`}</Text>
      <Text>{saving() ? "Saving" : "Saved"}</Text>
      <TextButton label="First" onPress={() => void setValue("first")} />
      <TextButton label="Second" onPress={() => void setValue("second")} />
      <TextButton label="Third" onPress={() => void setValue("third")} />
      <TextButton label="Add item" busyLabel="Adding…" loading={adding()} onPress={() => void addItem()} />
      <TextButton label="Note" onPress={() => void saveNote()} />
      <TextButton label="Refresh" onPress={() => void refresh()} />
      <TextButton label="Reset" onPress={() => void reset()} />
      <TextButton label="Sign out" onPress={() => void signOut()} />
      <FailureNote message={valueFailure()} onDismiss={() => valueFailure.set(null)} />
      <FailureNote message={addFailure()} onDismiss={() => addFailure.set(null)} onRetry={() => void addItem()} />
      <FailureNote message={noteFailure()} onDismiss={() => noteFailure.set(null)} />
    </View>
  );
}
mount(App);
