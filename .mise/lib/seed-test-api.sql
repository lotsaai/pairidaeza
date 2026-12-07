-- Seeds a fresh test database (.mise/lib/test-api.sh) after the test user's first sign-in: the bots the workspace fixture's
-- chats name (crates/pairidaezad/fixtures/workspace.json), with the fixture's ids, in the user's default space, in fixture order,
-- with their chats: the Launch team group, the Operations section and the pin, unread marks and order the sidebar started with.
INSERT INTO bots (id, organization_id, space_id, created_by, definition, created_at, updated_at)
SELECT bot.id, s.organization_id, s.id, u.id,
  jsonb_build_object('name', bot.name, 'color', bot.color, 'instructions', bot.instructions),
  now() + bot.position * interval '1 millisecond', now() + bot.position * interval '1 millisecond'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
CROSS JOIN (VALUES
  (1, 'chief', 'Chief of Staff', '#F2622A', 'Keep my week on track. Flag what needs a decision from me, handle the rest.'),
  (2, 'inbox', 'Inbox', '#9B5CF6', 'Triage my email. Archive noise, draft routine replies, never send without asking.'),
  (3, 'researcher', 'Researcher', '#3B82F6', 'Dig through support, sales calls and analytics. Cite sources.'),
  (4, 'writer', 'Writer', '#D9508A', 'Write short, plain copy in our voice. No buzzwords.'),
  (5, 'sales', 'Sales', '#3EC5A8', 'Research accounts and draft outreach. Keep the CRM current.'),
  (6, 'finance', 'Finance', '#F5A03C', 'File receipts, reconcile the card, flag anything over budget.'),
  (7, 'triage', 'Bug Triage', '#6A6BF5', 'Label new issues, close duplicates, reproduce what you can.')
) AS bot (position, id, name, color, instructions);

INSERT INTO threads (id, organization_id, space_id, bot_id, created_at)
SELECT id, organization_id, space_id, id, created_at FROM bots
WHERE id IN ('chief', 'inbox', 'researcher', 'writer', 'sales', 'finance', 'triage');

-- The group keeps the id the fixture's messages are filed under.
INSERT INTO threads (id, organization_id, space_id, name)
SELECT 'launch', s.organization_id, s.id, 'Launch team'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default;

INSERT INTO thread_bots (thread_id, space_id, bot_id, position)
SELECT 'launch', t.space_id, member.bot_id, member.position
FROM threads t
CROSS JOIN (VALUES (0, 'researcher'), (1, 'writer'), (2, 'sales')) AS member (position, bot_id)
WHERE t.id = 'launch';

INSERT INTO sections (id, organization_id, space_id, user_id, name)
SELECT 'ops', s.organization_id, s.id, u.id, 'Operations'
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default;

INSERT INTO thread_states (thread_id, user_id, space_id, pinned, unread, section_id, position)
SELECT state.thread_id, u.id, s.id, state.pinned, state.unread, state.section_id, state.position
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
CROSS JOIN (VALUES
  ('chief', true, true, NULL::text, 0),
  ('inbox', false, true, NULL, 1),
  ('researcher', false, false, NULL, 2),
  ('writer', false, false, NULL, 3),
  ('sales', false, false, NULL, 4),
  ('finance', false, false, 'ops', 5),
  ('triage', false, false, 'ops', 6),
  ('launch', false, false, NULL, 7)
) AS state (thread_id, pinned, unread, section_id, position);

-- The default bot's chat stays last, as it did.
INSERT INTO thread_states (thread_id, user_id, space_id, position)
SELECT b.id, u.id, s.id, 8
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
JOIN bots b ON b.space_id = s.id AND b.is_default;
