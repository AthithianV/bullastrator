# Plan 7: Bringing RBAC Down to Individual Queues

> Status: **📅 planned** · Required for v1.0 (`crates/docs/user_management.md`)

Right now, Bullastrator's web RBAC stops at the **connection** boundary. If a
workspace `MEMBER` is granted `EDITOR` on a Redis connection, they can inspect
and retry jobs on *every* queue living in that Redis instance. That works well
for small teams or isolated staging environments, yet real production Redis
hosts often mix harmless queues (`email-notifications`) alongside sensitive
ones (`billing-payouts`, `auth-tokens`).

Plan 7 brings least-privilege access down to individual queues — without
reintroducing the complexity we cleaned out in [Plan 4](PLAN_4_WEB_AND_RBAC.md).

---

## Layering Queue Overrides on Connection Roles

When designing granular queue access, the tempting extreme is throwing away
connection-level roles and forcing admins to grant every queue manually. Anyone
who has managed a Redis cluster with 40 BullMQ queues knows how tedious that
gets when onboarding a new developer who just needs read-only access to staging.

Instead, we plan to **layer `user_queue_roles` on top of `user_connection_roles`**
with clear precedence:

> `GLOBAL_ADMIN` → Workspace `ADMIN` → Queue override (if present) → Connection default

A small team can keep assigning a single connection role, while a larger team
can leave a member with no blanket connection grant (or `VIEWER` by default)
and grant `EDITOR` or `VIEWER` only on specific queues. The cost of that
flexibility is that queue listing (`ConnectionService::list_queues`,
`FolderService`, `TabService`) can no longer return a connection's synced queue
list verbatim — every read path becomes user-scoped.

---

## Why We Still Won't Add Folder-Level Roles

People naturally ask: *"Why not assign permissions to folders?"* Early on we
actually had `user_folder_roles`, and dropped it for good reason. In
Bullastrator, folders are **UI views, not security containers**: the same queue
can be added to multiple custom folders, and every queue always lives inside the
non-editable default connection folder. Assigning an ACL to a folder creates
impossible conflicts and accidental privilege escalation through the default
folder. Keeping security anchored strictly to `workspace → connection → queue`
keeps the rulebook easy to reason about.

---

## Keying Grants by `(connection_id, queue_name)`

BullMQ queues are dynamic — they can be flushed from Redis and re-discovered
during `sync_queues`. If queue permissions only pointed at an internal `queues.id`
UUID that gets deleted and re-created during a sync cycle, admins would silently
lose permissions. Keying `user_queue_roles` by `(user_id, connection_id, queue_name)`
keeps grants durable across Redis flushes (at the minor cost that renaming a
queue in application code creates a new name without automatic migration).

---

## What Remains to Build

- Add the `user_queue_roles` SQLite migration (with clear action tiers separating
  read inspection, job retries/edits, and destructive queue controls) and
  cascade cleanup when workspace members or connections are removed.
- Thread per-queue authorization and user-filtered queue lists through
  `QueueService`, `JobService`, `FolderService`, and `TabService`.
- Extend `/roles` and `/roles/options` with Workspace `ADMIN` scoping, add a
  searchable `Queues` tab inside `RoleManagement.svelte`, and enforce per-queue
  permissions across the UI and RBAC integration tests.
