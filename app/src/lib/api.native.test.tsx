import { expect, test } from "nsh/test";
import { expiredTokens, start } from "../../testing/test-app";

test("native expired credentials refresh before workspace load and persist rotated tokens", async () => {
  const app = await start("../../testing/api-test-app.tsx", { storage: { "pairidaeza.tokens": expiredTokens } });
  await app.waitFor("text:Items: openai");
  expect(app.storage()["pairidaeza.tokens"]).not.toBe(expiredTokens);
});
