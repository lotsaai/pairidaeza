import { host } from "nsh";
import { openOnboardingAt } from "../src/features/models";
import { authenticatedRequest, setTransport } from "../src/lib/auth";
import "../App";

const SIGN_INS = "/api/v1/me/model-sign-ins";

const deviceCode = {
  mode: "device_code",
  id: "0193f2a4-6b1c-7c3e-9d2a-5e8f1a2b3c4d",
  provider: "chatgpt",
  verificationUri: "https://auth.openai.com/codex/device",
  userCode: "WXYZ-2345",
  expiresInSeconds: 900,
};

setTransport(async (path, method = "GET", body, signal) => {
  if (!path.startsWith(SIGN_INS)) return authenticatedRequest(path, method, body, signal);
  if (method === "POST" && path === SIGN_INS) return Response.json(deviceCode, { status: 201 });
  if (method === "DELETE") return new Response(null, { status: 204 });
  return Response.json({ status: "pending" });
});

host.on<string>("open-onboarding", (path) => openOnboardingAt(path));
