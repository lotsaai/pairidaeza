-- Seeds the runs Activity lists (.mise/lib/test-api.sh, after the transcripts are imported, so a run can answer a seeded message).
-- No worker takes them: a run that waits on a person waits with no wake, and a running run holds a lease that never expires.
--   Chief of Staff waits for an answer to "what does this week look like?" (Needs attention).
--   Sales runs in Launch team on "looks good. @Sales sanity check the business tier bit" (Working); Researcher's answer there settled.
--   Finance's introduction completed two days ago; Researcher's failed ten days ago (Recent, with a dated label).
--   Stopper (app/src/features/conversations/sidebar.test.tsx: Stop puts the run in Recent as Cancelled) runs until the test stops it.
--   Model chooser's introduction failed on a model its provider does not know, so its chat offers Choose a model
--   (app/src/features/models/models.test.tsx).
WITH seed (n, thread_id, bot_id, status, trigger, source_message_id, error, error_kind, age) AS (VALUES
  (1, '019b0a00-0000-7000-8000-000000000001', '019b0a00-0000-7000-8000-000000000001', 'waiting_input', 'user',
    '019af000-0000-7000-8000-0000000000c2', NULL, NULL, interval '50 minutes'),
  (2, '019b0a00-0000-7000-8000-000000000008', '019b0a00-0000-7000-8000-000000000005', 'running', 'user',
    '019af000-0000-7000-8000-0000000000a5', NULL, NULL, interval '36 minutes'),
  (3, '019b0a00-0000-7000-8000-000000000008', '019b0a00-0000-7000-8000-000000000003', 'completed', 'user',
    '019af000-0000-7000-8000-0000000000a2', NULL, NULL, interval '39 minutes'),
  (4, '019b0a00-0000-7000-8000-000000000006', '019b0a00-0000-7000-8000-000000000006', 'completed', 'created', NULL, NULL, NULL,
    interval '2 days'),
  (5, '019b0a00-0000-7000-8000-000000000003', '019b0a00-0000-7000-8000-000000000003', 'failed', 'created', NULL,
    'The model provider refused the request.', 'provider', interval '10 days'),
  (6, '019b0a00-0000-7000-8000-000000000130', '019b0a00-0000-7000-8000-000000000130', 'running', 'created', NULL, NULL, NULL,
    interval '1 minute'),
  (7, '019b0a00-0000-7000-8000-000000000133', '019b0a00-0000-7000-8000-000000000133', 'failed', 'created', NULL,
    'Unknown model for that provider', 'unknown_model', interval '2 minutes')
), tasks_made AS (
  INSERT INTO tasks (id, organization_id, space_id, thread_id, bot_id, user_id, status, created_at, updated_at)
  SELECT ('019b0a00-0000-7000-8000-0000000004' || lpad(seed.n::text, 2, '0'))::uuid, t.organization_id, t.space_id, t.id,
    seed.bot_id::uuid, u.id,
    CASE seed.status WHEN 'completed' THEN 'completed' WHEN 'failed' THEN 'failed' ELSE 'open' END,
    now() - seed.age, now() - seed.age
  FROM seed
  JOIN threads t ON t.id = seed.thread_id::uuid
  JOIN organizations o ON o.id = t.organization_id
  JOIN users u ON u.id = o.personal_user_id
  RETURNING id, organization_id, space_id, thread_id, bot_id, user_id
)
INSERT INTO runs (id, organization_id, space_id, thread_id, bot_id, task_id, user_id, status, trigger, source_message_id, error,
  error_kind, lease_owner, lease_fence, lease_expires_at, started_at, completed_at, created_at, updated_at)
SELECT ('019b0a00-0000-7000-8000-0000000005' || lpad(seed.n::text, 2, '0'))::uuid, k.organization_id, k.space_id, k.thread_id,
  k.bot_id, k.id, k.user_id, seed.status, seed.trigger, seed.source_message_id::uuid, seed.error, seed.error_kind,
  CASE WHEN seed.status = 'running' THEN '019b0a00-0000-7000-8000-000000000600'::uuid END, CASE WHEN seed.status = 'running' THEN 1 ELSE 0 END,
  CASE WHEN seed.status = 'running' THEN now() + interval '100 years' END,
  CASE WHEN seed.status <> 'waiting_input' THEN now() - seed.age END,
  CASE WHEN seed.status IN ('completed', 'failed') THEN now() - seed.age END,
  now() - seed.age, now() - seed.age
FROM seed
JOIN tasks_made k ON k.id = ('019b0a00-0000-7000-8000-0000000004' || lpad(seed.n::text, 2, '0'))::uuid;
