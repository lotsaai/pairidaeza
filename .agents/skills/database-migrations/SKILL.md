---
name: database-migrations
description: "Use when creating or changing PostgreSQL migrations in pairidaezad-storage."
---

# Change Pairidaeza application persistence

Application-owned PostgreSQL persistence belongs in `crates/pairidaezad-storage`, not `pairidaezad/src/axumext`. Keep the `webui` PostgreSQL tower-sessions integration separate; do not rewrite it into sqlc.

## Create a migration

1. Read `sqlc.json`, `.mise/tasks/migration/add`, and existing application migrations before changing the schema.
2. Invoke `mise run migration:add <description>`. The task MUST execute `sqlx migrate add --reversible --source crates/pairidaezad-storage/postgres/migrations <description>`.
3. Confirm the CLI created matching `<version>_<description>.up.sql` and `.down.sql` files. Never create migration files with an editor, heredoc, copy, or rename. Never invent timestamps or add a down file later to disguise a one-way migration.
4. Edit the CLI-created up migration with the schema change. Edit its matching down migration with the reverse operation. Never edit an existing migration (see below). Obtain approval before any destructive database operation.
5. Put application queries in `crates/pairidaezad-storage/postgres/queries/`. Run `mise run generate:sql:pairidaezad-storage`. Generated Rust belongs in `crates/pairidaezad-storage/src/pgdb/`; never edit generated query implementations. Keep module declarations private and expose named items through re-exports in `lib.rs`.
6. Exercise up, down, then up against a disposable PostgreSQL database. Verify the affected query behavior through existing mise test tasks. Database tests use `test-context` with per-test databases and asynchronous teardown, never `#[sqlx::test]` or ignored tests. SQLx owns migrations; sqlc-generated code uses tokio-postgres through deadpool-postgres.

Preserve existing migration versions and SQL when moving ownership. Do not create a new migration merely to move files. Do not restore deleted persistence code or invent schema to make sqlc run. If SQL inputs are absent, report that query generation cannot yet be verified.

## Migrations are immutable

A migration is immutable once it exists in any commit, applied anywhere or not. Never edit, reformat, re-comment, rename or delete it, not even to fix a comment: SQLx checksums the whole file, so any byte change makes `database:prepare` fail with "was previously applied but has been modified" on every database that ran it. Every schema change, fix or correction goes in a new migration made with `mise run migration:add`. The only migration files you may edit are the ones `migration:add` created in the current uncommitted change.
