# User settings

Moved from `persistent-domain.md` (T7). One table and one revisioned route; it needs no design beyond the shape.

- [ ] **Depends on:** T1.
- [ ] **Change:**
  - Add `user_settings (user_id PK, revision, preferences JSONB with a typed protocol shape, appearance)`.
  - Add `GET` and revisioned `PUT /me/settings`.
  - `preferences` and `appearance` leave the fixture.
- [ ] **Unit:** 409 on a stale revision. Unknown fields are rejected.
- [ ] **Live:** toggle "send with Enter" and switch to dark appearance, restart, reload. Pass: both persist on web and desktop.
