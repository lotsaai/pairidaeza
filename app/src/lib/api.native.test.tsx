import { expect, test } from "nsh/test";
import { expiredTokens, start } from "../../testing/test-app";

test("native expired credentials refresh before workspace load and persist rotated tokens", async () => {
  const app = await start("../../testing/api-test-app.tsx", { storage: { "pairidaeza.tokens": expiredTokens } });
  // The workspace load finishes after the refresh; the stored tokens are the rotated ones.
  await app.waitFor("text:ready");
  expect(app.storage()["pairidaeza.tokens"]).not.toBe(expiredTokens);
});
