-- Seeds a fresh test database (.mise/lib/test-api.sh) after the test user's first sign-in, in the user's default space.
--
-- Two sets of bots, each with its chat:
--   1. The workspace's bots (ids ...0000000000NN): the bots the workspace fixture's chats name
--      (crates/pairidaezad/fixtures/workspace.json), with the fixture's ids, in fixture order, with the Launch team group, the
--      Operations section and the pin, unread marks and order the sidebar started with. Tests only read them.
--   2. One bot per test that changes data (ids ...0000000001NN). A test opens its own bot by name and changes nothing else, so no
--      test sees what another did. Their messages are in seed-test-transcripts.json, with ids ...00000001NNMM.
INSERT INTO bots (id, organization_id, space_id, created_by, definition, created_at, updated_at)
SELECT bot.id::uuid, s.organization_id, s.id, u.id,
  jsonb_build_object('name', bot.name, 'color', bot.color, 'instructions', bot.instructions),
  now() + bot.position * interval '1 millisecond', now() + bot.position * interval '1 millisecond'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
CROSS JOIN (VALUES
  (1, '019b0a00-0000-7000-8000-000000000001', 'Chief of Staff', '#F2622A', 'Keep my week on track. Flag what needs a decision from me, handle the rest.'),
  (2, '019b0a00-0000-7000-8000-000000000002', 'Inbox', '#9B5CF6', 'Triage my email. Archive noise, draft routine replies, never send without asking.'),
  (3, '019b0a00-0000-7000-8000-000000000003', 'Researcher', '#3B82F6', 'Dig through support, sales calls and analytics. Cite sources.'),
  (4, '019b0a00-0000-7000-8000-000000000004', 'Writer', '#D9508A', 'Write short, plain copy in our voice. No buzzwords.'),
  (5, '019b0a00-0000-7000-8000-000000000005', 'Sales', '#3EC5A8', 'Research accounts and draft outreach. Keep the CRM current.'),
  (6, '019b0a00-0000-7000-8000-000000000006', 'Finance', '#F5A03C', 'File receipts, reconcile the card, flag anything over budget.'),
  (7, '019b0a00-0000-7000-8000-000000000007', 'Bug Triage', '#6A6BF5', 'Label new issues, close duplicates, reproduce what you can.'),
  -- app/mobile.test.tsx
  (101, '019b0a00-0000-7000-8000-000000000101', 'Pocket relay', '#6A6BF5', ''),       -- mobile chat sends a message and reopens it from the chat list
  (102, '019b0a00-0000-7000-8000-000000000102', 'Pocket approver', '#6A6BF5', ''),    -- mobile approval answers once and answered options stay disabled
  (103, '019b0a00-0000-7000-8000-000000000103', 'Pocket actions', '#6A6BF5', ''),     -- mobile message actions quote a reply and retain a reaction
  -- app/App.test.tsx
  (104, '019b0a00-0000-7000-8000-000000000104', 'Sender', '#6A6BF5', ''),             -- sending a message shows it and a reply arrives
  (105, '019b0a00-0000-7000-8000-000000000105', 'Quoted', '#6A6BF5', ''),             -- a reply is quoted above the message it sends
  (106, '019b0a00-0000-7000-8000-000000000106', 'Reacted', '#6A6BF5', ''),            -- a reaction shows under its message
  -- app/shell.test.tsx
  (107, '019b0a00-0000-7000-8000-000000000107', 'Doomed panel', '#6A6BF5', ''),       -- deleting the open chat closes its panel
  -- app/src/features/bots/bots.test.tsx
  (108, '019b0a00-0000-7000-8000-000000000108', 'Contested', '#6A6BF5', ''),          -- an edit made on another device shows the conflict and keeps the local draft
  (109, '019b0a00-0000-7000-8000-000000000109', 'Instructed', '#6A6BF5', ''),         -- instruction edits persist on reload
  -- app/src/features/conversations/transcript.test.tsx
  (110, '019b0a00-0000-7000-8000-000000000110', 'Long history', '#6A6BF5', ''),       -- older messages load as the reader scrolls up, one page at a time
  (111, '019b0a00-0000-7000-8000-000000000111', 'Dated', '#6A6BF5', ''),              -- a divider opens the transcript, and messages sent together share it
  (112, '019b0a00-0000-7000-8000-000000000112', 'Reaction keeper', '#6A6BF5', ''),    -- a reaction shows under its message, not as a message of its own, and survives a fresh session
  -- app/src/lib/async-ui.test.tsx
  (113, '019b0a00-0000-7000-8000-000000000113', 'Renamed', '#6A6BF5', ''),            -- typing a bot name writes only the bot, and its chat shows the new name
  (114, '019b0a00-0000-7000-8000-000000000114', 'Pin here', '#6A6BF5', ''),           -- pinning a chat moves its row at once and saves only the chat's own state
  (115, '019b0a00-0000-7000-8000-000000000115', 'Dimmed', '#6A6BF5', ''),             -- deleting a bot dims its row until the server answers and removes its chat after
  (116, '019b0a00-0000-7000-8000-000000000116', 'Card holder', '#6A6BF5', 'Keep notes short.'), -- an answer waits for the save: the buttons are disabled, then the card shows the answer
  (117, '019b0a00-0000-7000-8000-000000000117', 'Listener', '#6A6BF5', ''),           -- a message shows Sending… until saved, and the reply arrives after the save
  (118, '019b0a00-0000-7000-8000-000000000118', 'Logout pin', '#6A6BF5', ''),         -- Log out waits while a save is pending
  -- app/src/features/conversations/sidebar.test.tsx
  (119, '019b0a00-0000-7000-8000-000000000119', 'Pin keeper', '#6A6BF5', ''),         -- a pin survives a new session
  (120, '019b0a00-0000-7000-8000-000000000120', 'Sectioned', '#6A6BF5', ''),          -- a new section holds its chat in a new session
  (121, '019b0a00-0000-7000-8000-000000000121', 'Keys upper', '#6A6BF5', ''),         -- Alt+Up moves a bot row up within its group, and stops at the top
  (122, '019b0a00-0000-7000-8000-000000000122', 'Keys lower', '#6A6BF5', ''),         -- the same test
  (123, '019b0a00-0000-7000-8000-000000000123', 'Drag upper', '#6A6BF5', ''),         -- dragging a bot row above another reorders them
  (124, '019b0a00-0000-7000-8000-000000000124', 'Drag lower', '#6A6BF5', ''),         -- the same test
  -- crates/webui/tests/browser_session_events.rs
  (125, '019b0a00-0000-7000-8000-000000000125', 'Streamed', '#6A6BF5', ''),           -- a reply streams through the browser server
  -- app/App.test.tsx (routines: seed_test_api in test-api.sh adds the routines these bots start with)
  (126, '019b0a00-0000-7000-8000-000000000126', 'Routine keeper', '#6A6BF5', ''),     -- a routine is created, edited and deleted from the bot panel
  (127, '019b0a00-0000-7000-8000-000000000127', 'Routine runner', '#6A6BF5', ''),     -- running a routine logs the run (routine "Morning digest")
  -- app/mobile.test.tsx
  (128, '019b0a00-0000-7000-8000-000000000128', 'Pocket routines', '#6A6BF5', ''),    -- mobile routine is created, changed, paused, run and deleted
  (129, '019b0a00-0000-7000-8000-000000000129', 'Pocket crowd', '#6A6BF5', ''),       -- mobile routine past the bot's limit (50 active routines and "Overflow digest")
  -- app/src/features/conversations/sidebar.test.tsx (seed-test-runs.sql gives it a running run)
  (130, '019b0a00-0000-7000-8000-000000000130', 'Stopper', '#6A6BF5', ''),            -- Stop puts the run in Recent as Cancelled
  -- app/src/features/models/models.test.tsx
  (131, '019b0a00-0000-7000-8000-000000000131', 'Model picker', '#6A6BF5', ''),       -- a bot's model and thinking are picked in its panel
  (132, '019b0a00-0000-7000-8000-000000000132', 'Composer pick', '#6A6BF5', ''),      -- the model beside Send shows with its preference on and saves the bot
  (133, '019b0a00-0000-7000-8000-000000000133', 'Model chooser', '#6A6BF5', ''),      -- Choose a model opens the folded Settings at the model row (seed-test-runs.sql: a failed run)
  (134, '019b0a00-0000-7000-8000-000000000134', 'Routine model', '#6A6BF5', '')       -- a routine's model and thinking level are saved and shown
) AS bot (position, id, name, color, instructions);

-- Every seeded bot's own chat; the default bot got its chat at sign-in.
INSERT INTO threads (id, organization_id, space_id, bot_id, created_at)
SELECT id, organization_id, space_id, id, created_at FROM bots WHERE NOT is_default;

-- The group keeps the id the fixture's messages are filed under.
INSERT INTO threads (id, organization_id, space_id, name)
SELECT '019b0a00-0000-7000-8000-000000000008', s.organization_id, s.id, 'Launch team'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default;

INSERT INTO thread_bots (thread_id, space_id, bot_id, position)
SELECT '019b0a00-0000-7000-8000-000000000008', t.space_id, member.bot_id::uuid, member.position
FROM threads t
CROSS JOIN (VALUES
  (0, '019b0a00-0000-7000-8000-000000000003'),
  (1, '019b0a00-0000-7000-8000-000000000004'),
  (2, '019b0a00-0000-7000-8000-000000000005')
) AS member (position, bot_id)
WHERE t.id = '019b0a00-0000-7000-8000-000000000008';

INSERT INTO sections (id, organization_id, space_id, user_id, name)
SELECT '019b0a00-0000-7000-8000-000000000201', s.organization_id, s.id, u.id, 'Operations'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default;

INSERT INTO thread_states (thread_id, user_id, space_id, pinned, unread, section_id, position)
SELECT state.thread_id::uuid, u.id, s.id, state.pinned, state.unread, state.section_id::uuid, state.position
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
CROSS JOIN (VALUES
  ('019b0a00-0000-7000-8000-000000000001', true, true, NULL::text, 0),
  ('019b0a00-0000-7000-8000-000000000002', false, true, NULL, 1),
  ('019b0a00-0000-7000-8000-000000000003', false, false, NULL, 2),
  ('019b0a00-0000-7000-8000-000000000004', false, false, NULL, 3),
  -- The phone tests' bots sit high in the list, where a phone shows them without scrolling.
  ('019b0a00-0000-7000-8000-000000000101', false, false, NULL, 4),
  ('019b0a00-0000-7000-8000-000000000102', false, false, NULL, 5),
  ('019b0a00-0000-7000-8000-000000000103', false, false, NULL, 6),
  ('019b0a00-0000-7000-8000-000000000005', false, false, NULL, 7),
  ('019b0a00-0000-7000-8000-000000000006', false, false, '019b0a00-0000-7000-8000-000000000201', 8),
  ('019b0a00-0000-7000-8000-000000000007', false, false, '019b0a00-0000-7000-8000-000000000201', 9),
  ('019b0a00-0000-7000-8000-000000000008', false, false, NULL, 10),
  -- After the default bot's chat (position 11): first the rows whose tests check where they are listed, so the list draws them
  -- without scrolling; each reorder test's two rows are neighbours. Then the rest, in id order: a test scrolls to its row.
  ('019b0a00-0000-7000-8000-000000000121', false, false, NULL, 12),
  ('019b0a00-0000-7000-8000-000000000122', false, false, NULL, 13),
  ('019b0a00-0000-7000-8000-000000000123', false, false, NULL, 14),
  ('019b0a00-0000-7000-8000-000000000124', false, false, NULL, 15),
  ('019b0a00-0000-7000-8000-000000000119', false, false, NULL, 16),
  ('019b0a00-0000-7000-8000-000000000120', false, false, NULL, 17),
  ('019b0a00-0000-7000-8000-000000000104', false, false, NULL, 104),
  ('019b0a00-0000-7000-8000-000000000105', false, false, NULL, 105),
  ('019b0a00-0000-7000-8000-000000000106', false, false, NULL, 106),
  ('019b0a00-0000-7000-8000-000000000107', false, false, NULL, 107),
  ('019b0a00-0000-7000-8000-000000000108', false, false, NULL, 108),
  ('019b0a00-0000-7000-8000-000000000109', false, false, NULL, 109),
  ('019b0a00-0000-7000-8000-000000000110', false, false, NULL, 110),
  ('019b0a00-0000-7000-8000-000000000111', false, false, NULL, 111),
  ('019b0a00-0000-7000-8000-000000000112', false, false, NULL, 112),
  ('019b0a00-0000-7000-8000-000000000113', false, false, NULL, 113),
  ('019b0a00-0000-7000-8000-000000000114', false, false, NULL, 114),
  -- Pinned, so a new session draws its row until the test deletes it.
  ('019b0a00-0000-7000-8000-000000000115', true, false, NULL, 115),
  ('019b0a00-0000-7000-8000-000000000116', false, false, NULL, 116),
  ('019b0a00-0000-7000-8000-000000000117', false, false, NULL, 117),
  ('019b0a00-0000-7000-8000-000000000118', false, false, NULL, 118),
  ('019b0a00-0000-7000-8000-000000000126', false, false, NULL, 126),
  ('019b0a00-0000-7000-8000-000000000127', false, false, NULL, 127),
  ('019b0a00-0000-7000-8000-000000000128', false, false, NULL, 128),
  ('019b0a00-0000-7000-8000-000000000129', false, false, NULL, 129),
  ('019b0a00-0000-7000-8000-000000000130', false, false, NULL, 130)
) AS state (thread_id, pinned, unread, section_id, position);

-- The default bot's chat stays after the workspace's chats, as it did.
INSERT INTO thread_states (thread_id, user_id, space_id, position)
SELECT b.id, u.id, s.id, 11
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
JOIN bots b ON b.space_id = s.id AND b.is_default;

-- A payment the Finance bot made, so Settings > Approvals shows the spending limit (no route records a payment yet: a bot's approved
-- purchase does). app/src/features/approvals/approvals.test.tsx only reads it.
INSERT INTO payments (id, user_id, bot_id, site, amount, currency, created_at)
SELECT '019b0a00-0000-7000-8000-000000000501', u.id, '019b0a00-0000-7000-8000-000000000006', 'groceries.example.com', 2340, 'usd',
  '2026-11-28T06:00:00Z'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id;

-- app/src/features/models/models.test.tsx (the onboarding step): a space of the test user's with its own models and none chosen,
-- so nothing runs a bot there and the step shows in it. No other test opens it.
INSERT INTO spaces (id, organization_id, name, created_at, updated_at)
SELECT '019b0a00-0000-7000-8000-000000000302', o.id, 'Unmodelled', now() + interval '1 day', now() + interval '1 day'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO space_members (space_id, organization_id, user_id, role)
SELECT '019b0a00-0000-7000-8000-000000000302', o.id, o.personal_user_id, 'owner'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO space_setting_overrides (space_id, user_id, setting)
SELECT '019b0a00-0000-7000-8000-000000000302', o.personal_user_id, 'models'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;
