# Pairidaeza threat model

## Deployment assumptions

The intended deployment exposes `webui` and `pairidaezad` to the internet through Envoy. Envoy terminates public TLS. The cluster provides transparent network encryption, so the application listeners do not need to terminate TLS. This does not make requests from Envoy or inside the cluster trusted. Do not assume that Envoy authenticates users, or that firewall rules, PostgreSQL roles, or outbound network policy prevent a path, without deployment evidence.

`webui` is configured with the public HTTPS origin for cookie and origin checks. Its API base URL accepts HTTPS or loopback HTTP today. Transparent cluster encryption does not change that URL check. The choice of upstream URL is a deployment requirement, not an application authentication control.

## Entry points and trust boundaries

- Browsers send OAuth callbacks, session cookies, and API requests to `webui`. Browser clients can control paths, headers, query strings, and request bodies. `webui` owns the login transaction, session, refresh, and logout. It stores provider credentials in PostgreSQL and forwards requests with the signed-in user's access token to the configured API origin.
- Native clients use the system browser and the `ai.lotsa.pairidaeza:/auth` callback. A received callback is untrusted until the native flow verifies it against the pending login transaction. Native clients call the API with a bearer token, without a `webui` session.
- `pairidaezad` independently verifies Zitadel access tokens. Zitadel establishes identity. Pairidaeza uses verified issuer and subject, and decides access to organisations, spaces, and user-owned records. Network location and possession of an ID are not authorisation. Local JWT verification does not imply immediate provider-side revocation.
- PostgreSQL holds application records, wrapped keyrings, and the browser session integration. Session persistence is a separate integration, not proof of a separate database role. Application writes across services are coordinated by `pairidaezad-engine`. The key provider wraps or unwraps data keys. The `rotate-keys`, `rewrap-keys`, and `reseal` CLI commands are privileged operations, not HTTP routes.

## Assets and assumed attackers

Protect OAuth transaction state and credentials, browser sessions, native tokens, user profiles, membership and roles, bot and conversation records, message plaintext, model API keys, wrapped keyrings, and key-provider credentials. Messages use space-scoped keyrings and model credentials use user-scoped keyrings. Search stores keyed message tokens per space and decrypts candidates for ranking and snippets. Search tokens are not plaintext, but matching tokens can reveal equality patterns within their scope.

Assume an unauthenticated internet client, a hostile website, and a signed-in user with ordinary membership in their own space. A valid account may supply other users' or spaces' identifiers and untrusted stored content. Treat a compromised credential, database role, or workload as an explicit prerequisite when a finding needs it. Network encryption does not protect against an already-compromised endpoint.

## Review priorities

Prioritise OAuth callback and session handling, bearer validation, tenant ownership in reads and writes, search results and snippets, credential forwarding and storage, encryption context and key maintenance, untrusted input rendered in the client, and CI credential or permission changes. Use current code to distinguish deployed paths from fixtures and test helpers. Revisit this model when ingress, identity, tenant checks, storage permissions, or privileged operations change.
