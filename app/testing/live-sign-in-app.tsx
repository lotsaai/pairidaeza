import { host, Storage } from "nsh";
import "../App";

type Login = { authorizeUrl: string; user: string; password: string; chrome: string };
type WebDriverAnswer<T> = { value: T };

const DRIVER = "http://127.0.0.1:17812";
const CALLBACK = /ai\.lotsa\.pairidaeza:\/auth\?[^"\\\s]+/u;

async function driver<T>(method: string, path: string, body?: object): Promise<T> {
  const response = await fetch(`${DRIVER}${path}`, {
    method,
    headers: { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const answer = (await response.json()) as WebDriverAnswer<T>;
  if (!response.ok) throw new Error(`WebDriver ${method} ${path}: ${JSON.stringify(answer.value)}`);
  return answer.value;
}

async function submit(session: string, css: string, text: string) {
  const field = await driver<Record<string, string>>("POST", `/session/${session}/element`, { using: "css selector", value: css });
  await driver("POST", `/session/${session}/element/${Object.values(field)[0]}/value`, { text });
  const button = await driver<Record<string, string>>("POST", `/session/${session}/element`, {
    using: "css selector",
    value: "button[type='submit']",
  });
  await driver("POST", `/session/${session}/element/${Object.values(button)[0]}/click`, {});
}

async function callbackFrom(session: string): Promise<string> {
  for (const deadline = Date.now() + 60_000; Date.now() < deadline;) {
    const entries = await driver<{ message: string }[]>("POST", `/session/${session}/se/log`, { type: "performance" });
    for (const entry of entries) {
      const found = CALLBACK.exec(entry.message)?.[0];
      if (found) return found.replaceAll("\\u0026", "&");
    }
  }
  const page = await driver<string>("GET", `/session/${session}/url`);
  throw new Error(`the identity provider did not redirect to the app's callback; the browser is at ${page}`);
}

// Signs in at the provider in a browser and answers the redirect to the app's scheme it ends with. The desktop's part, handing that
// link to the running packaged app, is checked on its own (`.mise/lib/desktop-link-handoff.sh`).
async function signInAtProvider(login: Login): Promise<string> {
  const { sessionId } = await driver<{ sessionId: string }>("POST", "/session", {
    capabilities: {
      alwaysMatch: {
        "goog:chromeOptions": { binary: login.chrome, args: ["--headless=new"] },
        "goog:loggingPrefs": { performance: "ALL" },
      },
    },
  });
  try {
    await driver("POST", `/session/${sessionId}/timeouts`, { implicit: 20_000 });
    await driver("POST", `/session/${sessionId}/url`, { url: login.authorizeUrl });
    await submit(sessionId, "input[name='loginName']", login.user);
    await submit(sessionId, "input[type='password']", login.password);
    return await callbackFrom(sessionId);
  } finally {
    await driver("DELETE", `/session/${sessionId}`);
  }
}

host.on<Login>("sign-in-at-provider", (login) => {
  void Promise.all([Storage.removeItem("test.callback"), Storage.removeItem("test.callback-failed")])
    .then(() => signInAtProvider(login))
    .then(
      (callback) => Storage.setItem("test.callback", callback),
      (error: Error) => Storage.setItem("test.callback-failed", error.message),
    );
});
