import { expect, open, test } from "nsh/test";
import { fixtureData } from "../../testing/test-app";

test("native expired credentials refresh before workspace load and persist rotated tokens", async () => {
  const bootstrap = await fixtureData();
  bootstrap.user = { id: "subject", name: "Provider User", email: "user@example.com", emailVerified: true };
  bootstrap.documents.voice = { revision: 0, state: { ...bootstrap.documents.voice.state, serverUrl: "initial", connected: [] } };
  const rotated = { accessToken: "new-access", refreshToken: "new-refresh", expiresAt: null };
  const app = await open("../../testing/api-test-app.tsx", {
    storage: { "pairidaeza.tokens": JSON.stringify({ accessToken: "expired", refreshToken: "old-refresh", expiresAt: 0 }) },
    modules: {
      "pairidaeza/native": {
        "NativeAuth.refresh": (refreshToken: string) => {
          expect(refreshToken).toBe("old-refresh");
          return rotated;
        },
      },
    },
    network: {
      "GET */api/v1/data/bootstrap": (request) => {
        expect(request.headers.authorization).toBe("Bearer new-access");
        return { body: bootstrap };
      },
    },
  });
  await app.waitFor("text:Value: initial");
  expect(JSON.parse(app.storage()["pairidaeza.tokens"])).toEqual(rotated);
});
