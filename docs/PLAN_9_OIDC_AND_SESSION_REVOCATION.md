# Plan 9: Single-Provider OIDC & Session Revocation

> Status: **📅 planned** · Web / CLI authentication (`bullastrator_storage`, `bullastrator_core`, `bullastrator_web`, `bullastrator_cli`, `src/`)

Bullastrator's web mode currently relies on closed self-registration (first user
becomes `GLOBAL_ADMIN`) and admin-created accounts redeemed through single-use
`/set-password` links ([`crates/docs/user_management.md`](../crates/docs/user_management.md)).
That model is safe for small self-hosted teams, but larger teams need to sign
in through their existing identity provider (Google Workspace, Okta, Entra ID,
Keycloak, Authentik, etc.) and immediately cut off active sessions when someone
leaves.

Plan 9 adds **optional, single-provider OpenID Connect (OIDC)** with
**pre-provisioned-only accounts**, alongside local login, plus **admin session
revocation and account disabling**.

---

## Design Decisions

1. **Both login methods coexist.**
   - `local_login_enabled` defaults to `true` so existing instances keep working
     and admins always have a break-glass path if the IdP is misconfigured.
   - `oidc.enabled` defaults to `false`; operators turn it on when they have an
     HTTPS URL and an IdP client ready.
2. **Single provider only.**
   - One optional OIDC configuration block keeps `config.json`, CLI setup, UI
     state, and callback routing small and predictable. Multi-provider support
     can come later if real deployments ask for it.
3. **Pre-provisioned accounts only (no JIT creation).**
   - A `GLOBAL_ADMIN` must create the user in Bullastrator first. OIDC **never**
     inserts a new row into `users`.
   - This keeps strict control over who can enter Bullastrator even when an IdP
     holds an entire company directory, and lets admins assign workspace and
     connection roles before a user's first login.
4. **Reuse Bullastrator's opaque DB sessions.**
   - Both Local and OIDC logins call `UserService::create_auth_response(user)`
     and issue the same `HttpOnly`, `SameSite=Lax`, `Secure` `session` cookie.
   - RBAC, middleware, and audit logs stay untouched.
5. **Immediate offboarding via session revocation + account disabling.**
   - OIDC only talks to the IdP during login, while Bullastrator sessions last
     30 days (`SESSION_TTL_DAYS`). Disabling a user and/or revoking their
     sessions lets admins immediately lock out departed accounts without
     deleting `users` rows referenced by `audit_logs`.

Desktop mode (`desktop@bullastrator.local`) is unaffected by this plan.

---

## 1. Storage Schema (`bullastrator_storage`)

Add migration `m2026_12_27_01_add_oidc_and_session_revocation.sql` and register
it in [`crates/bullastrator_storage/src/migration/mod.rs`](../crates/bullastrator_storage/src/migration/mod.rs):

### `oidc_identities`
Maps an external IdP subject to a pre-provisioned local user.

```sql
CREATE TABLE IF NOT EXISTS "oidc_identities" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "user_id" TEXT NOT NULL,
    "issuer" TEXT NOT NULL,
    "subject" TEXT NOT NULL,
    "email" TEXT,
    "created_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,

    UNIQUE ("issuer", "subject"),
    UNIQUE ("user_id", "issuer"),

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS "idx_oidc_identities_user_id"
    ON "oidc_identities" ("user_id");
```

### `oidc_auth_states`
Stores short-lived CSRF `state` (SHA-256 hashed), `nonce`, and PKCE verifier so
callbacks survive restarts and never depend on in-memory maps.

```sql
CREATE TABLE IF NOT EXISTS "oidc_auth_states" (
    "state_hash" TEXT NOT NULL PRIMARY KEY,
    "nonce" TEXT NOT NULL,
    "pkce_verifier" TEXT NOT NULL,
    "expires_at" TIMESTAMP NOT NULL,
    "created_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS "idx_oidc_auth_states_expires_at"
    ON "oidc_auth_states" ("expires_at");
```

### `users.disabled_at`
Supports immediate lockout without destroying historical audit logs.

```sql
ALTER TABLE "users" ADD COLUMN "disabled_at" TIMESTAMP;
```

### Repository Methods
- **`OidcRepository`** (new, or methods on `UserRepository`):
  - `store_auth_state(state_hash, nonce, pkce_verifier, expires_at)`
  - `consume_auth_state(state_hash)` — single transaction: fetch if unexpired,
    delete immediately so a callback state can never be replayed; opportunistically
    prune expired rows.
  - `find_user_by_oidc_identity(issuer, subject)`
  - `link_oidc_identity(user_id, issuer, subject, email)`
  - `find_oidc_identity_by_user(user_id)`
  - `unlink_oidc_identity(user_id)`
- **`UserRepository` updates** ([`crates/bullastrator_storage/src/repositories/user.rs`](../crates/bullastrator_storage/src/repositories/user.rs)):
  - Add `disabled_at: Option<NaiveDateTime>` to `User` model.
  - Update `get_user_id(token_hash)` to also require the owning user is active:
    `users.disabled_at IS NULL`.
  - Add `revoke_all_user_sessions(user_id) -> u64` — sets `revoked_at = now` for
    all active sessions belonging to `user_id` and returns the count revoked.
  - Add `set_disabled(user_id, disabled: bool) -> User` — inside one
    transaction:
    - Refuse disabling the first user or the last active `GLOBAL_ADMIN` (same
      guardrail as `update_role`).
    - When disabling, set `disabled_at = now`, revoke all active sessions for
      `user_id`, and invalidate any unused `password_setup_tokens` for `user_id`.
    - When re-enabling, set `disabled_at = NULL`.
  - Extend user listing metadata (e.g., `has_password`, `oidc_linked`,
    `active_session_count`) so User Management can display auth state clearly
    without exposing `password_hash` or tokens.

---

## 2. Configuration (`bullastrator_core` & `bullastrator_cli`)

Extend `ServerSettings` in [`crates/bullastrator_core/src/state.rs`](../crates/bullastrator_core/src/state.rs):

```rust
pub struct ServerSettings {
    pub theme_color: String,
    pub vpn_restricted: bool,
    pub local_login_enabled: bool, // default: true
    pub oidc: Option<OidcSettings>,
}

pub struct OidcSettings {
    pub enabled: bool,             // default: false
    pub display_name: String,      // default: "SSO"
    pub issuer_url: String,        // e.g. "https://accounts.google.com"
    pub client_id: String,
    pub client_secret: String,     // prefer env var over config.json
    pub redirect_url: String,      // e.g. "https://queues.example.com/auth/oidc/callback"
    pub scopes: Vec<String>,       // default: ["openid", "email", "profile"]
}
```

In [`crates/bullastrator_cli/src/config.rs`](../crates/bullastrator_cli/src/config.rs):
- Add optional `#[serde(default = "default_true")] pub local_login_enabled: bool`
  and `#[serde(default)] pub oidc: Option<OidcConfig>` so existing `config.json`
  files continue to load unchanged.
- Support `BULLASTRATOR_OIDC_CLIENT_SECRET` overriding `config.oidc.client_secret`
  so secrets do not have to be stored on disk.
- Startup validation when `oidc.enabled == true`:
  - Require non-empty `issuer_url`, `client_id`, `client_secret`, and
    `redirect_url`.
  - Warn (or fail) if `redirect_url` is not HTTPS on a non-loopback host,
    matching the existing `Secure` cookie warning in `bullastrator_cli/src/main.rs`.
  - Refuse to start if both `local_login_enabled == false` and `oidc.enabled == false`.

---

## 3. Core Services (`bullastrator_core`)

### OIDC Service (`services/oidc.rs`)
Use **Authorization Code Flow with PKCE (S256)** and standard OIDC discovery:

1. **`start_login()`**:
   - Discover provider metadata from `{issuer_url}/.well-known/openid-configuration`
     (cache with sensible refresh when signing keys rotate).
   - Generate cryptographically random `state`, `nonce`, and PKCE verifier.
   - Store `sha256(state)`, `nonce`, and `pkce_verifier` in `oidc_auth_states`
     with a **10-minute TTL**.
   - Return the authorization URL with `response_type=code`, `scope`,
     `redirect_uri`, `state`, `nonce`, `code_challenge`, `code_challenge_method=S256`.
2. **`complete_login(code, state)`**:
   - Consume `state` via `consume_auth_state(sha256(state))`. Missing or expired
     state fails immediately.
   - Exchange `code` + `pkce_verifier` at the IdP token endpoint.
   - Verify the ID token signature against the provider JWKS, plus `iss`, `aud`,
     `exp`, and `nonce`.
   - Resolve the local user strictly in **pre-provisioned-only** mode:
     1. Look up `(issuer, subject)` in `oidc_identities`.
     2. If not linked yet, require `email_verified == true`, normalize email,
        and look up `users` by email:
        - **Found:** link `(issuer, subject)` to that `user_id` (fail if the user
          is already linked to a different `subject` for that issuer).
        - **Not found:** reject with `"No account found for this email. Ask a Bullastrator administrator to create your account."`
   - Reject if `user.disabled_at.is_some()` with a clear disabled-account error.
   - Return `user_service.create_auth_response(user)`.
3. **`unlink_identity(actor_user_id, target_user_id)`** (Global Admin only):
   - Deletes the user's `oidc_identities` row so an admin can reset a stale link
     if a user's IdP subject changes.

### User Service Updates ([`crates/bullastrator_core/src/services/user.rs`](../crates/bullastrator_core/src/services/user.rs))
- **`create_user`**: accept an optional `send_setup_link: Option<bool>` (default
  `true` for backwards compatibility):
  - `true`: current behavior — creates user with `password_hash = NULL` and
    returns a one-time `PasswordSetupGrant`.
  - `false`: creates user with `password_hash = NULL` and **no** setup token
    (pure SSO / OIDC-only account; admin can still issue a setup link later via
    `POST /users/{user_id}/setup-token`).
  - Make `setup_token` and `expires_at` optional on the response, or return a
    dedicated result carrying `{ user, setupToken?, expiresAt? }`.
- **`login`**:
  - Reject when `user.disabled_at.is_some()` (after verifying password, or with
    the generic `"Invalid email or password"` error to avoid account enumeration).
- **`set_password_with_token`**:
  - Already invalidated when a user is disabled; also reject if
    `user.disabled_at.is_some()`.
- **`revoke_user_sessions(actor_user_id, target_user_id)`** (Global Admin only):
  - Calls `repository.revoke_all_user_sessions(target_user_id)` and returns the
    number of revoked sessions.
- **`set_user_disabled(actor_user_id, target_user_id, disabled)`** (Global Admin only):
  - Calls `repository.set_disabled(target_user_id, disabled)`.
- **Security invariant on `local_login_enabled == false`**:
  - Reject `POST /auth/login` with HTTP `403` when local login is disabled.
  - Note: keep an operator escape hatch — re-enabling `local_login_enabled: true`
    in `config.json` and restarting restores local login for the break-glass
    `GLOBAL_ADMIN`.

---

## 4. Web API (`bullastrator_web`)

### Public Endpoints ([`crates/bullastrator_web/src/routes/user.rs`](../crates/bullastrator_web/src/routes/user.rs))
- `GET /auth/config` — returns:
  ```json
  {
    "localLoginEnabled": true,
    "registrationOpen": false,
    "oidc": {
      "enabled": true,
      "displayName": "SSO"
    }
  }
  ```
  (`oidc` is `null` when disabled. Existing `GET /auth/register` remains for
  compatibility.)
- `GET /auth/oidc/login` — returns `302` redirect to the IdP authorization URL
  (returns `404`/`400` if OIDC is disabled).
- `GET /auth/oidc/callback?code=...&state=...` — completes the login flow:
  - On success: sets the existing `Secure`, `HttpOnly`, `SameSite=Lax` `session`
    cookie, records `user.login` audit event (`metadata.method = "oidc"`), and
    redirects `302` to `/`.
  - On error (or `?error=...` from IdP): records a warning log (never logs
    secrets or raw tokens) and redirects `302` to `/login?error=<code>` with a
    mapped user-safe message (e.g., `oidc_unprovisioned`, `oidc_disabled`,
    `oidc_email_unverified`, `oidc_state_invalid`, `oidc_failed`).

### Global Admin Endpoints (behind `auth_middleware` + `global_admin_middleware`)
- `POST /users` — accepts optional `sendSetupLink: boolean` (default `true`).
- `POST /users/{user_id}/sessions/revoke` — revokes all active sessions for
  that user; returns `{ "revoked": <count> }`.
- `PATCH /users/{user_id}/status` — body `{ "disabled": true | false }`; disables
  (and revokes sessions + unused setup tokens) or re-enables the user.
- `DELETE /users/{user_id}/oidc` — unlinks the user's OIDC identity.

### Audit Events
| Action | Trigger | Metadata |
| :--- | :--- | :--- |
| `user.login` | OIDC callback succeeds | `{ "method": "oidc", "issuer": "..." }` |
| `user.oidc_link` | First-time pre-provisioned link | `{ "issuer": "..." }` |
| `user.oidc_unlink` | Admin unlinks OIDC identity | `{ "targetEmail": "..." }` |
| `user.sessions_revoke` | Admin revokes all user sessions | `{ "targetEmail": "...", "revoked": N }` |
| `user.disable` | Admin disables user | `{ "targetEmail": "...", "revoked": N }` |
| `user.enable` | Admin re-enables user | `{ "targetEmail": "..." }` |

---

## 5. Frontend UI (`src/`)

### [`LoginPage.svelte`](../src/lib/features/user/components/LoginPage.svelte)
- Fetch `GET /auth/config` on mount alongside session check.
- Render the email/password form when `localLoginEnabled` is `true`.
- Render a **"Continue with `<displayName>`"** button (full-page link to
  `/auth/oidc/login`) when `oidc?.enabled` is `true`.
- Show a divider (`or`) when both are visible.
- Read `?error=<code>` from the URL and display a clear inline error alert for
  pre-provisioned rejections, unverified email, disabled accounts, or expired
  state.

### [`UserManagementPanel.svelte`](../src/lib/features/user/components/UserManagementPanel.svelte)
- **Create User form:** when OIDC is enabled, add a toggle/radio:
  - *"OIDC / SSO only (no password link)"*
  - *"Send password setup link"*
- **User list & header badges:** show `Disabled`, `SSO`, or `Pending setup`
  badges so admins can tell how each user authenticates at a glance.
- **Session & account actions (Global Admin):**
  - **Revoke sessions** button (with confirmation) — kills active cookies
    immediately without disabling the account.
  - **Disable / Enable account** button (with confirmation, hidden/disabled for
    the first user and the last active `GLOBAL_ADMIN`).
  - **Unlink SSO** button (shown only when `oidcLinked` is `true`).

### API & Types
- Update [`src/lib/shared/apiServices/users.ts`](../src/lib/shared/apiServices/users.ts)
  and [`src/lib/features/user/interface/index.ts`](../src/lib/features/user/interface/index.ts)
  with `get_auth_config`, `revoke_user_sessions`, `set_user_disabled`, and
  `unlink_user_oidc`.

---

## 6. Security Checklist & Edge Cases

- **Never auto-link on unverified email:** `email_verified` must be strictly
  `true` before binding `(issuer, subject)` to an existing `users` row.
- **No replay of `state`:** `consume_auth_state` deletes the row inside a
  transaction before token exchange.
- **Validate all ID token claims:** signature (JWKS), `iss`, `aud`, `exp`, and
  `nonce` (and `pkce_verifier` sent to token endpoint).
- **No account creation on OIDC failure:** unprovisioned users are rejected
  before any session or user write happens.
- **No self-lockout / orphaned admin:** disallow disabling the first user or the
  last active `GLOBAL_ADMIN`.
- **Disabled users lose access on the very next request:** because
  `auth_middleware` calls `get_user_id`, adding `users.disabled_at IS NULL` to
  that query cuts off both API requests and active sessions immediately.
- **Secret handling:** keep `client_secret` out of `GET /auth/config`, audit
  metadata, logs, and error responses.

---

## 7. Automated Tests

Add integration tests in `crates/bullastrator_core/tests/` and
`crates/bullastrator_web/tests/` (using a small local mock OIDC HTTP server in
tests so no external network is needed):

- **Pre-provisioned link succeeds:** admin creates user with `send_setup_link: false`,
  OIDC callback with `email_verified: true` links `(issuer, subject)` and sets
  a valid `session` cookie.
- **Unprovisioned user rejected:** OIDC callback for an unknown email fails with
  `oidc_unprovisioned` and creates no row in `users`.
- **Unverified email rejected:** OIDC callback with `email_verified: false` does
  not link to an existing local account.
- **Subject mismatch rejected:** existing user linked to `subject-A` cannot be
  taken over by `subject-B` with the same email.
- **State replay & expiry rejected:** reusing or expiring `state` fails before
  token exchange.
- **Local login toggle:** `local_login_enabled = false` returns `403` on
  `POST /auth/login` while OIDC still works.
- **Revoke sessions:** `POST /users/{id}/sessions/revoke` invalidates all
  existing cookies for that user immediately (next request returns `401`).
- **Disable user:** `PATCH /users/{id}/status { disabled: true }` revokes active
  sessions, blocks local login, blocks OIDC login, and blocks password setup
  links; refuses disabling the first user or the last active `GLOBAL_ADMIN`.
- **Unlink OIDC:** `DELETE /users/{id}/oidc` removes the mapping so the admin can
  re-link cleanly.
- **RBAC guard:** non-`GLOBAL_ADMIN` callers receive `403` on all new admin
  endpoints.

---

## 8. Implementation Order

1. Add migration `m2026_12_27_01_add_oidc_and_session_revocation.sql`, models,
   and repository methods in `bullastrator_storage`.
2. Add `local_login_enabled` + `OidcSettings`, `services/oidc.rs`, and
   disable/revoke methods in `bullastrator_core`.
3. Add HTTP routes, audit events, and error mapping in `bullastrator_web`.
4. Add config fields, env override, and startup validation in `bullastrator_cli`.
5. Update `LoginPage.svelte`, `UserManagementPanel.svelte`, API services, and
   types in `src/`.
6. Add mock-IdP integration tests and update `crates/docs/web.md` and
   `crates/docs/user_management.md`.
