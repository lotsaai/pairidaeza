# Organization invites and shared spaces

Moved from `persistent-domain.md` (T8). Space invites, removing a member and leaving a space still write the mock document's `spaces` field; the real API refuses those writes, so the actions show a failure until this lands.

## Design to settle before the PRs

- **Email delivery.** Organization invites and outsider space invites go by email, and nothing in the project sends email today. Which service sends it, who owns that integration (an engine service or its own crate), and how tests prove delivery without a mock.
- **Leaving.** Bots, chats and routines made by the person who leaves pass to the space owner, and their routines are paused (settled from the product). The transfer touches bots, threads and routines in one unit of work, so it is an `Engine` operation.

## Scope

- [ ] **Depends on:** T3, and the routines plan for pausing a leaver's routines.
- [ ] **Change:**
  - Organization invites go by email from an owner or admin. Accepting one creates an `organization_members` row with the invited role, and gives the new member a private space of their own. Invites are stored as hashed tokens with an expiry.
  - Space invites go to an organization member directly, or to an outsider by email or link. A link works once and expires after 7 days, and the owner can cancel all open links. An outsider who accepts gets a `guest` organization membership: they get no seat and no other spaces, and only their `space_members` row for that one space. A guest who later accepts an organization invite becomes a full member and keeps their spaces.
  - Add routes to remove a member from an organization or a space and to leave either. Owners can neither be removed nor leave. Removal from the organization cascades to every space membership.
  - `openInvites` comes from the database.
- [ ] **Live:**
  - Use two real test identities. A invites B to A's organization, B accepts, and A adds B to a space.
  - Pass: B sees that space's bots and threads with B's own read state, and does not see A's other spaces.
  - A removes B from the organization. Pass: B gets 404 on the space and its bots.
