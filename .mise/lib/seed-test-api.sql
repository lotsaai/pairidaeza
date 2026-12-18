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
  (101, '019b0a00-0000-7000-8000-000000000101', 'Pocket relay', '#6A6BF5', ''),
  (102, '019b0a00-0000-7000-8000-000000000102', 'Pocket approver', '#6A6BF5', ''),
  (103, '019b0a00-0000-7000-8000-000000000103', 'Pocket actions', '#6A6BF5', ''),
  (104, '019b0a00-0000-7000-8000-000000000104', 'Sender', '#6A6BF5', ''),
  (105, '019b0a00-0000-7000-8000-000000000105', 'Quoted', '#6A6BF5', ''),
  (106, '019b0a00-0000-7000-8000-000000000106', 'Reacted', '#6A6BF5', ''),
  (107, '019b0a00-0000-7000-8000-000000000107', 'Doomed panel', '#6A6BF5', ''),
  (108, '019b0a00-0000-7000-8000-000000000108', 'Contested', '#6A6BF5', ''),
  (109, '019b0a00-0000-7000-8000-000000000109', 'Instructed', '#6A6BF5', ''),
  (110, '019b0a00-0000-7000-8000-000000000110', 'Long history', '#6A6BF5', ''),
  (111, '019b0a00-0000-7000-8000-000000000111', 'Dated', '#6A6BF5', ''),
  (112, '019b0a00-0000-7000-8000-000000000112', 'Reaction keeper', '#6A6BF5', ''),
  (113, '019b0a00-0000-7000-8000-000000000113', 'Renamed', '#6A6BF5', ''),
  (114, '019b0a00-0000-7000-8000-000000000114', 'Pin here', '#6A6BF5', ''),
  (115, '019b0a00-0000-7000-8000-000000000115', 'Dimmed', '#6A6BF5', ''),
  (116, '019b0a00-0000-7000-8000-000000000116', 'Card holder', '#6A6BF5', 'Keep notes short.'),
  (117, '019b0a00-0000-7000-8000-000000000117', 'Listener', '#6A6BF5', ''),
  (118, '019b0a00-0000-7000-8000-000000000118', 'Logout pin', '#6A6BF5', ''),
  (119, '019b0a00-0000-7000-8000-000000000119', 'Pin keeper', '#6A6BF5', ''),
  (120, '019b0a00-0000-7000-8000-000000000120', 'Sectioned', '#6A6BF5', ''),
  (121, '019b0a00-0000-7000-8000-000000000121', 'Keys upper', '#6A6BF5', ''),
  (122, '019b0a00-0000-7000-8000-000000000122', 'Keys lower', '#6A6BF5', ''),
  (123, '019b0a00-0000-7000-8000-000000000123', 'Drag upper', '#6A6BF5', ''),
  (124, '019b0a00-0000-7000-8000-000000000124', 'Drag lower', '#6A6BF5', ''),
  (125, '019b0a00-0000-7000-8000-000000000125', 'Streamed', '#6A6BF5', ''),
  (126, '019b0a00-0000-7000-8000-000000000126', 'Routine keeper', '#6A6BF5', ''),
  (127, '019b0a00-0000-7000-8000-000000000127', 'Routine runner', '#6A6BF5', ''),
  (128, '019b0a00-0000-7000-8000-000000000128', 'Pocket routines', '#6A6BF5', ''),
  (129, '019b0a00-0000-7000-8000-000000000129', 'Pocket crowd', '#6A6BF5', ''),
  (130, '019b0a00-0000-7000-8000-000000000130', 'Stopper', '#6A6BF5', ''),
  (131, '019b0a00-0000-7000-8000-000000000131', 'Model picker', '#6A6BF5', ''),
  (132, '019b0a00-0000-7000-8000-000000000132', 'Composer pick', '#6A6BF5', ''),
  (133, '019b0a00-0000-7000-8000-000000000133', 'Model chooser', '#6A6BF5', ''),
  (134, '019b0a00-0000-7000-8000-000000000134', 'Routine model', '#6A6BF5', ''),
  (135, '019b0a00-0000-7000-8000-000000000135', 'Crossed pin', '#6A6BF5', ''),
  (136, '019b0a00-0000-7000-8000-000000000136', 'Late pin', '#6A6BF5', '')
) AS bot (position, id, name, color, instructions);

INSERT INTO threads (id, organization_id, space_id, bot_id, created_at)
SELECT id, organization_id, space_id, id, created_at FROM bots WHERE NOT is_default;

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
  ('019b0a00-0000-7000-8000-000000000101', false, false, NULL, 4),
  ('019b0a00-0000-7000-8000-000000000102', false, false, NULL, 5),
  ('019b0a00-0000-7000-8000-000000000103', false, false, NULL, 6),
  ('019b0a00-0000-7000-8000-000000000005', false, false, NULL, 7),
  ('019b0a00-0000-7000-8000-000000000006', false, false, '019b0a00-0000-7000-8000-000000000201', 8),
  ('019b0a00-0000-7000-8000-000000000007', false, false, '019b0a00-0000-7000-8000-000000000201', 9),
  ('019b0a00-0000-7000-8000-000000000008', false, false, NULL, 10),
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

INSERT INTO thread_states (thread_id, user_id, space_id, position)
SELECT b.id, u.id, s.id, 11
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
JOIN bots b ON b.space_id = s.id AND b.is_default;

INSERT INTO payments (id, user_id, bot_id, site, amount, currency, created_at)
SELECT '019b0a00-0000-7000-8000-000000000501', u.id, '019b0a00-0000-7000-8000-000000000006', 'groceries.example.com', 2340, 'usd',
  '2026-11-28T06:00:00Z'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id;

INSERT INTO spaces (id, organization_id, name, created_at, updated_at)
SELECT '019b0a00-0000-7000-8000-000000000302', o.id, 'Unmodelled', now() + interval '1 day', now() + interval '1 day'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO space_members (space_id, organization_id, user_id, role)
SELECT '019b0a00-0000-7000-8000-000000000302', o.id, o.personal_user_id, 'owner'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO space_setting_overrides (space_id, user_id, setting)
SELECT '019b0a00-0000-7000-8000-000000000302', o.personal_user_id, 'models'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

-- spaces.test.tsx renames this space from two sessions.
INSERT INTO spaces (id, organization_id, name, created_at, updated_at)
SELECT '019b0a00-0000-7000-8000-000000000303', o.id, 'Stale name', now() + interval '2 days', now() + interval '2 days'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO space_members (space_id, organization_id, user_id, role)
SELECT '019b0a00-0000-7000-8000-000000000303', o.id, o.personal_user_id, 'owner'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

-- memory.test.tsx saves this space's memory from two sessions; its bot Scribe holds the memory.
INSERT INTO spaces (id, organization_id, name, created_at, updated_at)
SELECT '019b0a00-0000-7000-8000-000000000304', o.id, 'Notebook', now() + interval '3 days', now() + interval '3 days'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO space_members (space_id, organization_id, user_id, role)
SELECT '019b0a00-0000-7000-8000-000000000304', o.id, o.personal_user_id, 'owner'
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO bots (id, organization_id, space_id, created_by, definition, created_at, updated_at)
SELECT '019b0a00-0000-7000-8000-000000000137', o.id, '019b0a00-0000-7000-8000-000000000304', o.personal_user_id,
  jsonb_build_object('name', 'Scribe', 'color', '#6A6BF5', 'instructions', ''), now(), now()
FROM organizations o WHERE o.personal_user_id IS NOT NULL;

INSERT INTO threads (id, organization_id, space_id, bot_id, created_at)
SELECT id, organization_id, space_id, id, created_at FROM bots WHERE id = '019b0a00-0000-7000-8000-000000000137';
