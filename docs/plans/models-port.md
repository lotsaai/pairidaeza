# Models: port the reference app's model settings and their use

The reference app is the spec, read from its code: `apps/web/src/pages/model-settings/**`, `pages/shell/bots/bot-panel.tsx`, `pages/shell/chat/chat-model-picker.tsx`, `pages/shell/composer/**`, `pages/routines/routine-editor/model-settings.tsx`, `pages/onboarding/**`, `apps/api/src/routes/models.ts`, `packages/adapters/src/models/**`, `packages/adapters/src/runs/turn/**`. The settings-port work before this (commit `oyynotxz`) did not follow it.

Out of scope (user decision, 2026-12-15): credits and billing, hosted credit offerings, local CLI providers.

## Status

| Part | State |
|---|---|
| Inventory of the reference and of ours | done |
| Server: run model resolution, pinning, bot model, role validation, role catalog (live listing of the connection), account defaults, disconnect preview, send gating | ported; Rust tests pass |
| UI: Models settings, bot panel picker, composer picker, send-error links, space policy (offers no model without billing, as the reference app), maker marks | ported; `mise verify` passes on every suite (2026-12-15); untested: the locked bot row (no lock is possible without billing) and the "Connect a model to start a run." link (the test user always has a model) |
| UI: routine editor model, onboarding model step, bot panel's collapsed Settings section | ported; `mise verify` passes on every suite (2026-12-16) |

## Approved differences to port

Run time:
- One selected model: space lock, run pin, bot's model, organization main model, main role, deployment default (also when the main model has no working connection). Backups only when the selected model cannot start; never for a bot's fixed connection, a lock, an organization connection or a pinned run. A lock never falls back.
- Thinking: the bot's level, else the main model's when the bot runs the main model; a lock keeps the bot's level only for the same model.
- A run keeps the model it started on; routines can pin a model and thinking level.
- The bot carries provider, model, connection and thinking level, validated as the reference app does, with the lock refusal.
- Role saving validated as the reference app does.
- Role catalog from the server, with serving connections; `seesImages` from the server.
- The account's `needsModel`, default provider, model and connection.
- Disconnect preview from the server.
- "Connect a model to start a run." when nothing can run; no introduction while a model is needed.

UI:
- Bot panel: the shared model picker and Thinking select, saved as edited, locked label under a space lock.
- Composer model picker behind "Model picker in chat", its thinking panel and shortcuts; send-error links.
- Routine editor Advanced: Model and Thinking.
- Space policy lock: the shared picker over deployment-served models.
- Toasts for Saved, Disconnected and save failures; role save errors with the server's message and Retry.
- First connection only when a model is needed and nothing is connected.
- Non-main role pickers: the Default row.
- Onboarding "Connect a model" step.
