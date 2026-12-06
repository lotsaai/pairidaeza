-- Seeds a fresh test database (.mise/lib/test-api.sh) after the test user's first sign-in: the bots the workspace fixture's
-- chats name (crates/pairidaezad/fixtures/workspace.json), with the fixture's ids, in the user's default space, in fixture order.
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
