# Plan 6: One Binary to Self-Host — The Bullastrator CLI Story

> Status: **✅ done** · Active on `feat/bullastrator-cli` (`crates/bullastrator_cli/`)

Once `bullastrator_web` could embed the SvelteKit frontend directly inside
Axum, deploying Bullastrator on a team VM suddenly didn't need Docker Compose,
Node.js, or an Nginx reverse proxy just to serve static assets. `bullastrator_cli`
turns the whole web application into a single PocketBase-style binary: run
`bullastrator start`, answer a few first-run prompts, and your queue dashboard
is live.

---

## Why `clap` Replaced Our Custom Argument Parser

The very first version of `bullastrator_cli` shipped with a ~250-line
hand-rolled parser reading `std::env::args()`. At the start, when there were
only `start` and `init` and a couple of flags, writing it manually kept the
dependency tree tiny.

That simplicity didn't last. As soon as real deployment options piled on —
`--vpn-restricted` conflicting with `--no-vpn-restricted`, validating `--port`
is `>= 1`, supporting `--non-interactive` overrides for provisioning scripts,
subcommand aliases (`configure`), and clean `--help` / `--version` output —
hand-written argument parsing became noisy and fragile.

So we replaced the custom parser with **`clap` derive** (`cli.rs`), while still
mapping `clap`'s structs into our own clean `Command` enum. Keeping that
internal enum means CLI parsing tests (`tests/cli.rs`) stay decoupled from
`clap` internals, and adding new flags takes a few annotated fields instead of
bespoke match arms. The trade-off is a modest compile-time dependency in a
workspace that already compiles `sqlx`, `axum`, and `reqwest`.

---

## Interactive Onboarding vs Headless Automation

On a developer's VPS, `bullastrator start` creates `~/.config/bullastrator/config.json`
interactively (`onboarding.rs`), walking through bind address, port, SQLite path,
`encryption.key` path, theme color presets, and VPN IP restriction. In CI or
automated VM provisioning, interactive prompts hang. Passing `--non-interactive`
with override flags skips prompting completely while persisting the exact same
`config.json` format.

As covered in [Plan 2](PLAN_2_STORAGE_AND_SECURITY.md), headless Linux VMs
can't rely on desktop keyrings (`keyutils` drops on reboot; `dbus-secret-service`
doesn't exist). Generating a `0600` `encryption.key` file beside `config.json`
— with `BULLASTRATOR_ENCRYPTION_KEY` taking precedence — ensures encrypted Redis
credentials survive reboots without manual re-entry. The operational contract is
simple: back up `encryption.key` alongside `bullastrator.db`, because losing
the key makes saved Redis passwords unrecoverable.

---

## Built-In Signed Self-Updates (`bullastrator update`)

Waiting on distro packages (`apt`, `rpm`, `brew`) slows down shipping fixes to
self-hosted users. Inspired by modern single-binary CLIs, `bullastrator update`
fetches `cli-latest.json`, verifies the **SHA-256** checksum and **Minisign**
signature against the embedded public key (overridable via `--pubkey` and
`--manifest-url` for forks), and atomically swaps the running binary. The
trade-off is file permissions: if installed system-wide in `/usr/local/bin`,
operators run `sudo bullastrator update` and restart their `systemd` unit.

---

## What Remains Before Shipping

- Expose optional trusted proxy (`X-Forwarded-For`) configuration in
  `config.json` and CLI flags for reverse-proxied HTTPS setups. (The session
  cookie is now always `Secure`; there is deliberately no setting to turn it
  off, so a reverse proxy must terminate HTTPS.)
- Run live end-to-end verification of `install.sh` and `bullastrator update`
  against a tagged GitHub release, plus a clean-room `systemd` VM backup and
  restore drill (`bullastrator.db` + `encryption.key`).
