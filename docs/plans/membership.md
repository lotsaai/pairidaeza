# Organization invites and shared spaces

Moved from `persistent-domain.md` (T8). Organization invitations are emailed through the configured transport, and their links copy as well.

## Design to settle before the PRs

- **Leaving.** Bots, chats and routines made by the person who leaves pass to the space owner, and their routines are paused (settled from the product). The transfer touches bots, threads and routines in one unit of work, so it is an `Engine` operation.

## Scope

- [ ] **Depends on:** T3, and the routines plan for pausing a leaver's routines.
- [ ] **Change:**
  - Organization invites are links an owner or admin creates for an address. Accepting one creates an `organization_members` row with the invited role, and gives the new member a private space of their own. Invites are stored as hashed tokens with an expiry.
  - Space invites go to an organization member directly, or to an outsider by link. A link works once and expires after 7 days, and the owner can cancel all open links. An outsider who accepts gets a `guest` organization membership: they get no seat and no other spaces, and only their `space_members` row for that one space. A guest who later accepts an organization invite becomes a full member and keeps their spaces.
  - Add routes to remove a member from an organization or a space and to leave either. Owners can neither be removed nor leave. Removal from the organization cascades to every space membership.
  - `openInvites` comes from the database.
