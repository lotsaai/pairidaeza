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

Authentication and provider profiles use real Zitadel OIDC. Bot definitions persist in PostgreSQL; other application documents remain mock data.
ID tokens must use ES256 or EdDSA; RSA signatures are rejected. Signing keys for tests are generated in memory, never stored in the source tree.

- `POST /auth/logout`: clear the browser session.
- `GET /api/v1/user`: the authenticated provider profile.
- `GET /healthz`: public health response.
- `GET /api/v1/openapi.json`: public protocol document.
- `GET /api/v1/docs`: public Scalar API documentation.
- `GET /api/v1/data/bootstrap`: `{user,documents:{namespace:{revision,state}}}`.
- `PATCH /api/v1/data/documents/{namespace}`: `{revision,changes}` shallow fixture updates; returns `{revision,state}`. A stale revision returns HTTP 409.
- `GET /api/v1/bots`: list the authenticated owner's persisted bots.
- `POST /api/v1/bots`: create a bot and return HTTP 201 with `StoredBot`.
- `GET /api/v1/bots/{id}`: load an owned bot, or return HTTP 404.
- `PUT /api/v1/bots/{id}`: save at the supplied revision; return the saved `StoredBot`, HTTP 409 with the current `StoredBot`, or HTTP 404.
- `DELETE /api/v1/bots/{id}`: delete an owned bot and return HTTP 204; bots it created stay with `parentBotId` cleared. The owner's default bot (`isDefault`), seeded as "Assistant" at bootstrap, returns HTTP 409. Missing bots return HTTP 404.
- `workspace.account` and `workspace.bots` remain read-only through the generic document API.

Web uses the same-origin session cookie. Native clients send
`Authorization: Bearer <token>`. The bootstrap user is the actual authenticated
provider profile. Fixture JSON lives in `crates/pairidaezad/fixtures/`.
Documents are process-local mocks. Mock data does not imply mock authentication.

## Server module ownership

`crates/pairidaezad/src/server.rs` configures provider discovery, JWT verification,
the PostgreSQL pool, and server lifecycle. Run `mise run migration:run` before
starting the API. The task invokes the SQLx CLI. Startup and requests do not
migrate or seed bot data.
`api.rs` composes domain routers under `/api/v1` and exposes public health/OpenAPI routes.

- `bots.rs` owns bot HTTP handlers and uses `protocol` requests and response payloads.
- `workspace.rs` combines persisted bots and provider identity with fixture bootstrap and document updates.
- `mock_api.rs` owns fixture loading and per-owner mock document state.

Bot handlers return typed results. `error.rs` implements `IntoResponse` once for
the server error type; handlers propagate errors without matching HTTP outcomes.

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

Navigation, selection, searches, filters, unsent drafts, attachment selections, open dialogs, reveal/sample animations and layout preferences remain client-owned. Generic document mutations use one operation per `PATCH /api/v1/data/documents/{namespace}` with `{revision, changes}`, one request in flight per namespace, whole-field replacement of changed fields, rebase on HTTP 409, and rollback of only the failed operation. Bot definitions persist through the engine's generated PostgreSQL queries. Bot replies and routine results remain simulated.

## Existing limitations, not implemented integrations

- Model, voice, memory and connector forms do not establish real provider connections. Existing discarded API credentials are not promoted to secure storage.
- Mock vault fields are ordinary application data. Use fake values only; this is not a secure credential vault.
- File and photo attachments still send filenames, not file uploads.
- Invite/referral/download URLs remain fixture examples, not real delivery services.
- Password update/account deletion/import/export and other existing server-required actions are not made real by loading mock data through HTTP.
- UI fixture tests use NSH's network stubs. They do not prove real Zitadel authentication.
- Spaces and membership remain mock data scoped to each authenticated account.
- Schedules, computer provisioning, tool invocation and Rig construction are not implemented by these routers.

Verification evidence is reported separately from this inventory; API coverage is not a claim of exhaustive automated UI coverage.

