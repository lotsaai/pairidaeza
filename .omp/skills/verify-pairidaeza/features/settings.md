# Settings navigation

Users open Settings, move between sections, and return to the workspace with the close button. Settings is one dialog on every width: a sidebar on wide windows, a sideways-scrolling strip with Previous and Next settings sections buttons on narrow ones.

## Sub-features

- `settings-account-entry` opens Settings from Account.
- `settings-search-entry` opens a section through global command search (`Settings: <section>`).
- `settings-sections` switches between General, Usage, and Organization.
- `settings-close` returns through Close user settings.
- `settings-strip` scrolls the narrow strip with Previous and Next settings sections.
- `settings-busy` keeps settings open and its sections fixed while a section's work runs.

## How to get to it (user POV)

Open Account at the sidebar footer and choose Settings. Alternatively press Command+K and search for `Settings: General`. Choose a section. Return to the workspace with the close button. In a phone-sized window, the sections are a strip above the page.

## Driving it with NSH

Preconditions:

- Use the existing `app/testing/test-app.ts` fixture app and `app/App.test.tsx` journeys.
- Desktop tests use 1280 × 800. The phone-layout journey uses 390 × 844. A narrow macOS window is not an iOS or Android device proof.

- **Run.** Use `mise run test:desktop -- --trace` for the real desktop host or `mise run test:web -- --trace` for browser rendering.
- **Account entry.** `await app.press("role:button[Account]")`, then `await app.press("text:Settings")`. Require `text:Send with Enter`.
- **Usage section.** `await app.press("role:button[Usage]")` must remove `text:Send with Enter`.
- **Close.** `await app.press("role:button[Close user settings]")` must return to the workspace.
- **Search entry.** Press `mod+k`, type `Settings: General` into `text:Search chats, bots and pages`, then press Enter. Require `text:Send with Enter`. Record this separately; the Account entry test does not cover it.
- **Phone section navigation.** In the 390 × 844 fixture app, open Account then Settings. Press `label:Settings >> role:button[Organization]`, require `text:Members`, press `label:Settings >> role:button[General]`, then `role:button[Close user settings]` and require Account.
- **Proof.** Retain each action and resulting section or conversation. For header or layout changes, capture real-target screenshots before and after each return control. Do not infer button placement from a headless selector pass.

## Gotchas

- A section's title, its line and Close user settings sit in one header on every width; there is no Back to workspace.
- Launch team must be the initial fixture conversation for the desktop return checks. If seed data changes, report the failed precondition and update the maintained journey deliberately.
- `Delete organization` lives in the `Organization options` menu; opening that menu does not require pressing it. Do not destroy shared data during navigation verification.
- These fixture journeys do not prove that changed settings survive an authenticated API reload. Verify that separately when persistence is the requested behaviour.
