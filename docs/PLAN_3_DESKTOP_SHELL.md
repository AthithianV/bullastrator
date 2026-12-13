# Plan 3: Inside the Desktop Shell — Direct Tauri IPC vs Localhost HTTP

> Status: **✅ done** · Living architecture notes for `crates/bullastrator_desktop/`

Once `bullastrator_core` and `bullastrator_storage` existed, exposing them to
the Svelte UI inside Tauri came with a classic desktop design fork: should the
desktop app spin up an internal `localhost` HTTP server so the frontend only
ever talks REST, or talk directly through Tauri IPC commands?

---

## Direct Tauri IPC Over `AppState`

Running Axum on `127.0.0.1:<random_port>` inside Tauri is appealing on paper —
you only maintain one transport layer. In practice, it drags web server baggage
onto the user's laptop: port conflicts, OS firewall popups, figuring out how to
authenticate local WebView requests against a loopback socket, and keeping an
HTTP listener alive alongside the desktop lifecycle.

Instead, `bullastrator_desktop` initializes `AppState` once during Tauri startup
and exposes thin `#[tauri::command]` wrappers (`src/commands/*.rs`) directly
over Tauri's native IPC bridge. There is no open TCP port, no CORS dance, and
no localhost attack surface.

The cost of that choice is maintaining two thin adapter layers — Tauri IPC
commands for desktop and Axum routes (`bullastrator_web`) for the browser —
plus a small transport switch in the frontend. Keeping both layers strictly
pass-through over `bullastrator_core` makes sure features never drift between
Desktop and Web.

---

## One User Schema, Even Without Login

Desktop users shouldn't have to register an account and type a password just
to inspect their local Redis. At the same time, writing `if is_desktop` branches
into every SQL query and service method in `bullastrator_core` would have made
the core brittle and hard to test.

The compromise was simple: on desktop boot, `initialize_default_desktop_user`
ensures a passwordless local account (`desktop@bullastrator.local`) and a
default `"Bullastrator"` workspace exist in SQLite, and hands that `user_id` into
every service call. Because `password_hash` is empty, that account can never log
in over web `/auth/login`, while `bullastrator_core` gets to enforce ownership,
tabs, and workspaces through one unified codepath.

---

## Native Chrome Where It Matters

Desktop apps feel subtly "off" when they fight OS window conventions. Rather
than forcing one identical frame everywhere, `bullastrator_desktop` splits
titlebar chrome by platform:

- **macOS** uses Tauri's `TitleBarStyle::Overlay` with hidden title text and
  inset native traffic lights.
- **Windows and Linux** turn off OS decorations (`decorations(false)`) and
  render our custom Svelte `TitleBar`, packing window controls, `QueueSearch`,
  and the built-in `tauri_plugin_updater` popover into a single compact header.

Combined with single-instance locking, `bullastrator://` deep-link hooks, and
`resume-focus` window events so the UI refreshes stale queue views when you
alt-tab back in, the shell stays lightweight while still feeling native.
