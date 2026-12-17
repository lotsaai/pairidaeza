
-- name: GetApprovalsUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- name: GetApprovalsMember :one
SELECT u.id FROM users u
JOIN space_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id);

-- name: LockApprovalsMember :one
SELECT u.id FROM users u
JOIN space_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id)
FOR UPDATE OF m;

-- name: GetApprovalMode :one
SELECT mode FROM approval_modes WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid;

-- name: UpsertApprovalMode :one
INSERT INTO approval_modes (user_id, space_id, mode) VALUES (sqlc.arg(user_id), sqlc.narg(space_id)::uuid, sqlc.arg(mode))
ON CONFLICT (user_id, space_id) DO UPDATE SET mode = EXCLUDED.mode
RETURNING mode;

-- name: HasApprovalModel :one
SELECT (CASE
  WHEN sqlc.narg(space_id)::uuid IS NOT NULL AND EXISTS (
    SELECT 1 FROM space_setting_overrides o
    WHERE o.space_id = sqlc.narg(space_id)::uuid AND o.user_id = sqlc.arg(user_id) AND o.setting = 'models'
  ) THEN EXISTS (
    SELECT 1 FROM space_model_role_choices c
    WHERE c.space_id = sqlc.narg(space_id)::uuid AND c.user_id = sqlc.arg(user_id) AND c.role = 'approval'
  )
  ELSE EXISTS (SELECT 1 FROM model_role_choices c WHERE c.user_id = sqlc.arg(user_id) AND c.role = 'approval')
END)::boolean AS available;

-- name: ListApprovalRules :many
SELECT id, effect, match_kind, match_value, created_at FROM approval_rules
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid
ORDER BY created_at, id;

-- name: UpsertApprovalRule :one
INSERT INTO approval_rules (id, user_id, space_id, effect, match_kind, match_value, match_key)
VALUES (sqlc.arg(id), sqlc.arg(user_id), sqlc.narg(space_id)::uuid, sqlc.arg(effect), sqlc.arg(match_kind), sqlc.arg(match_value),
  sqlc.arg(match_key))
ON CONFLICT (user_id, space_id, match_kind, match_key) DO UPDATE SET
  id = CASE WHEN approval_rules.effect = EXCLUDED.effect AND approval_rules.match_value = EXCLUDED.match_value
    THEN approval_rules.id ELSE EXCLUDED.id END,
  created_at = CASE WHEN approval_rules.effect = EXCLUDED.effect AND approval_rules.match_value = EXCLUDED.match_value
    THEN approval_rules.created_at ELSE now() END,
  effect = EXCLUDED.effect,
  match_value = EXCLUDED.match_value
RETURNING id, effect, match_kind, match_value, created_at;

-- name: DeleteApprovalRule :many
DELETE FROM approval_rules
WHERE id = sqlc.arg(id) AND user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid
RETURNING id;

-- name: GetConfirmationsOverride :one
SELECT EXISTS (
  SELECT 1 FROM space_setting_overrides
  WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND setting = 'confirmations'
) AS overridden;

-- name: InsertConfirmationsOverride :many
INSERT INTO space_setting_overrides (space_id, user_id, setting) VALUES (sqlc.arg(space_id), sqlc.arg(user_id), 'confirmations')
ON CONFLICT DO NOTHING
RETURNING space_id;

-- name: DeleteConfirmationsOverride :many
DELETE FROM space_setting_overrides o
WHERE o.space_id = sqlc.arg(space_id) AND o.user_id = sqlc.arg(user_id) AND o.setting = 'confirmations'
RETURNING o.space_id;

-- name: DeleteSpaceApprovalRules :many
DELETE FROM approval_rules r WHERE r.space_id = sqlc.arg(space_id)::uuid AND r.user_id = sqlc.arg(user_id)
RETURNING r.id;

-- name: DeleteSpaceApprovalMode :many
DELETE FROM approval_modes a WHERE a.space_id = sqlc.arg(space_id)::uuid AND a.user_id = sqlc.arg(user_id)
RETURNING a.mode;

-- name: CopyAccountApprovalRules :many
INSERT INTO approval_rules (id, user_id, space_id, effect, match_kind, match_value, match_key, created_at)
SELECT uuidv7(), r.user_id, sqlc.arg(space_id)::uuid, r.effect, r.match_kind, r.match_value, r.match_key, r.created_at
FROM approval_rules r WHERE r.user_id = sqlc.arg(user_id) AND r.space_id IS NULL
RETURNING id;

-- name: CopyAccountApprovalMode :many
INSERT INTO approval_modes (user_id, space_id, mode)
SELECT a.user_id, sqlc.arg(space_id)::uuid, a.mode FROM approval_modes a WHERE a.user_id = sqlc.arg(user_id) AND a.space_id IS NULL
RETURNING mode;

-- name: GetSpendingLimit :one
SELECT l.amount, l.currency, l.period, l.starts_at, p.timezone FROM spending_limits l
LEFT JOIN user_preferences p ON p.user_id = l.user_id
WHERE l.user_id = sqlc.arg(user_id);

-- name: UpsertSpendingLimit :one
INSERT INTO spending_limits (user_id, amount, currency, period) VALUES (sqlc.arg(user_id), sqlc.arg(amount), sqlc.arg(currency), sqlc.arg(period))
ON CONFLICT (user_id) DO UPDATE SET
  amount = EXCLUDED.amount,
  currency = EXCLUDED.currency,
  starts_at = CASE WHEN EXCLUDED.period = 'none' AND spending_limits.period <> 'none' THEN now() ELSE spending_limits.starts_at END,
  period = EXCLUDED.period
RETURNING user_id;

-- name: DeleteSpendingLimit :many
DELETE FROM spending_limits l WHERE l.user_id = sqlc.arg(user_id)
RETURNING l.user_id;

-- name: SpentSince :one
SELECT COALESCE(SUM(amount), 0)::bigint AS spent FROM payments
WHERE user_id = sqlc.arg(user_id) AND currency = sqlc.arg(currency) AND released_at IS NULL AND created_at >= sqlc.arg(since);

-- name: HasCountedPayment :one
SELECT EXISTS (SELECT 1 FROM payments WHERE user_id = sqlc.arg(user_id) AND released_at IS NULL) AS paid;

-- name: ListRecentPayments :many
SELECT p.id, p.site, p.amount, p.currency, p.created_at, b.definition AS bot_definition
FROM payments p
LEFT JOIN bots b ON b.id = p.bot_id
  AND EXISTS (SELECT 1 FROM space_members m WHERE m.space_id = b.space_id AND m.user_id = p.user_id)
WHERE p.user_id = sqlc.arg(user_id) AND p.released_at IS NULL
ORDER BY p.created_at DESC, p.id DESC
LIMIT sqlc.arg(take)::bigint;
