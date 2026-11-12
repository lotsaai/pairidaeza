import { expect, open, test } from "nsh/test";

test("web bootstrap and save use cookie authentication without bearer tokens", async () => {
  const user = { id: "subject", name: "Provider User", email: "user@example.com", emailVerified: true };
  const app = await open("./api-test-app.tsx", {
    platform: "web",
    storage: { "pairidaeza.tokens": JSON.stringify({ accessToken: "old-native-token", refreshToken: null, expiresAt: null }) },
    network: {
      "GET */api/v1/data/bootstrap": (request) => {
        expect(request.headers.authorization).toBe(undefined);
        return { body: { user, documents: { test: { revision: 0, state: { value: "initial", items: [] } } } } };
      },
      "PATCH */api/v1/data/documents/test": (request) => {
        expect(request.headers.authorization).toBe(undefined);
        expect(request.headers["x-pairidaeza-request"]).toBe("1");
        return { body: { revision: 1, state: { value: "first", items: [] } } };
      },
    },
  });
  await app.waitFor("text:Value: initial");
  await app.press("role:button[First]");
  await app.waitUntil(() => app.requests().some(({ method }) => method === "PATCH"));
  await app.waitFor("Saved");
});
