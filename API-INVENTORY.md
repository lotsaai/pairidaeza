# UI API inventory

Scope: real account identity alongside server-hosted mock application data, not real integrations or agent execution.

| Namespace      | UI surfaces and API-backed state                                                                                                                                                                                                                                                                    |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `workspace`    | Account/preferences/appearance/model/approval preference; organizations; spaces/members/invites; sidebar sections and chat ordering; bots/groups; messages/replies/reactions/questions/unread markers; routines and mock run history; pages; skills; artifacts; referral and app/documentation URLs |
| `models`       | Provider/model catalog, connection summaries, model roles                                                                                                                                                                                                                                           |
| `voice`        | Provider/voice catalogs, connection summaries and speech configuration                                                                                                                                                                                                                              |
| `memory`       | Connection summary, scope and provider configuration                                                                                                                                                                                                                                                |
| `vault`        | Mock entries and their editable fields                                                                                                                                                                                                                                                              |
| `usage`        | Mock usage summary and model breakdown                                                                                                                                                                                                                                                              |
| `computer`     | Provider catalog/configuration, access toggle and devices                                                                                                                                                                                                                                           |
| `approvals`    | Mode, rules, checker availability and tool catalog                                                                                                                                                                                                                                                  |
| `integrations` | App/plugin/MCP catalogs, connected accounts, installed parts, sign-ins, bot assignments, servers, sources and GitHub preview fixture                                                                                                                                                                |
| `templates`    | Directory listings and complete bot prompts                                                                                                                                                                                                                                                         |

## HTTP contract

Authentication and provider profiles are real Zitadel OIDC. Application documents remain mock data.
ID tokens must use ES256 or EdDSA; RSA signatures are rejected. Signing keys for tests are generated in memory, never stored in the source tree.

- `GET /auth/session`: authenticated provider user, or HTTP 401.
- `POST /auth/logout`: clear the browser session or revoke the supplied native credential.
- `GET /api/user`: the authenticated provider profile.
- `GET /healthz`: public health response.
- `GET /openapi.json`: public protocol document.
- `GET /api/data/bootstrap`: `{user,documents:{namespace:{revision,state}}}`.
- `PATCH /api/data/documents/{namespace}`: `{revision,changes}` shallow field updates; returns `{revision,state}`. A stale revision returns HTTP 409.
- `workspace.account` and `workspace.bots` remain read-only through the generic document API.
- Bot persistence routes from the rejected implementation are not registered.

Web uses the same-origin session cookie. Native clients send
`Authorization: Bearer <token>`. The bootstrap user is the actual authenticated
provider profile. Fixture JSON lives in `crates/pairidaezad/fixtures/`.
Documents are process-local mocks. Mock data does not imply mock authentication.

## Server module ownership

`crates/pairidaezad/src/server.rs` configures provider discovery and JWT verification,
then combines two routers without declaring endpoints:

- `mock_api.rs`: owns fixture loading, per-owner document state, bootstrap and revisioned document updates.
- `api.rs`: owns the real profile API and public health/OpenAPI routes, separate from fixture state.

HTTP error conversion lives in `error.rs`. Each module owns its route definitions and handlers.

### HTTP telemetry

Both HTTP servers apply the shared `telemetry::HttpTelemetry` middleware after
composing routes. The SDK extracts incoming trace context, creates server spans,
and returns trace context in response headers. The browser API proxy propagates
the active context to the API. Completion logs carry the request span context.

`http.server.request.duration` is an OTLP histogram in seconds, labelled only by
normalized method, matched route template and response status. Its count provides
request/error rates. Unmatched requests share an empty route label.

Query strings are hidden from the SDK before span creation and restored before
handlers run, preventing OAuth callback codes from entering telemetry.
Headers, cookies and request bodies are not recorded by this middleware.

Local mise configuration exports OTLP HTTP/protobuf to `http://127.0.0.1:4318`.
Use the standard `OTEL_EXPORTER_OTLP_*` variables to override collector settings.
The desktop viewer UI is available at `http://127.0.0.1:8000`.

## Local-only state

Navigation, selection, searches, filters, unsent drafts, attachment selections, open dialogs, reveal/sample animations and layout preferences remain client-owned. Mock document mutations use one operation per `PATCH /api/data/documents/{namespace}` with `{revision, changes}`, one request in flight per namespace, whole-field replacement of changed fields, a rebase over server state on HTTP 409, and rollback of only the failed operation. Bot replies and routine results remain simulated.

## Existing limitations, not implemented integrations

- Model, voice, memory and connector forms do not establish real provider connections. Existing discarded API credentials are not promoted to secure storage.
- Mock vault fields are ordinary application data. Use fake values only; this is not a secure credential vault.
- File and photo attachments still send filenames, not file uploads.
- Invite/referral/download URLs remain fixture examples, not real delivery services.
- Password update/account deletion/import/export and other existing server-required actions are not made real by loading mock data through HTTP.
- UI fixture tests use NSH's network stubs. They do not prove real Zitadel authentication.
- Spaces and membership remain mock data scoped to each authenticated account.
- Bot persistence, schedules, computer provisioning, tool invocation and Rig construction are not implemented by these routers.

Verification evidence is reported separately from this inventory; API coverage is not a claim of exhaustive automated UI coverage.

