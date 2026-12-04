import { expect, open, test } from "nsh/test";
import { fixtureData } from "../../testing/test-app";

test("web bootstrap and save use cookie authentication without bearer tokens", async () => {
  const bootstrap = await fixtureData();
  bootstrap.user = { id: "subject", name: "Provider User", email: "user@example.com", emailVerified: true };
  const voice = { ...bootstrap.documents.voice.state, serverUrl: "initial", connected: [] };
  bootstrap.documents.voice = { revision: 0, state: voice };
  const app = await open("../../testing/api-test-app.tsx", {
    platform: "web",
    storage: { "pairidaeza.tokens": JSON.stringify({ accessToken: "old-native-token", refreshToken: null, expiresAt: null }) },
    network: {
      "GET */api/v1/data/bootstrap": (request) => {
        expect(request.headers.authorization).toBe(undefined);
        return { body: bootstrap };
      },
      "PATCH */api/v1/data/documents/voice": (request) => {
        expect(request.headers.authorization).toBe(undefined);
        expect(request.headers["x-pairidaeza-request"]).toBe("1");
        return { body: { revision: 1, state: { ...voice, serverUrl: "first" } } };
      },
    },
  });
  await app.waitFor("text:Value: initial");
  await app.press("role:button[First]");
  await app.waitUntil(() => app.requests().some(({ method }) => method === "PATCH"));
  await app.waitFor("Saved");
});
