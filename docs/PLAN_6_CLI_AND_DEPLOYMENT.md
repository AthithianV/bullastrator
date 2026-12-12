# Plan 6: CLI & Single-Binary Deployment

Status: **🔄 in progress** (active on `feat/bullastrator-cli`)

Single-binary server CLI (`bullastrator`) embedding the SvelteKit web UI,
Axum API server, SQLite migrations, persistent headless key management, and
signed self-updates.

## Architecture & Boundaries

- **`crates/bullastrator_cli/`**: Parses subcommands with `clap` (`cli.rs`),
  manages `~/.config/bullastrator/config.json` (`config.rs`), runs interactive
  first-run prompts (`onboarding.rs`), verifies/applies binary updates
  (`updater.rs`), and boots `bullastrator_web::server::serve_with_config` with
  `serve_frontend: true`.
- **Headless key persistence**: Uses `BULLASTRATOR_ENCRYPTION_KEY` or
  `encryption.key` (`0600` beside `config.json`) via
  `initialize_encryption_key_from_file`.
- **Operator guide**: [`docs/getting_started/cli_deployment.md`](getting_started/cli_deployment.md).

## Feature Milestones

### M1: CLI Command Surface & Configuration
- [x] `clap` subcommands: `start`, `init` (alias `configure`), `config`, `update`
- [x] Config resolution (`--config` / `BULLASTRATOR_CONFIG` / XDG default `~/.config/bullastrator/config.json`)
- [x] Persistent `Config` fields (`bind_address`, `port`, `database_path`, `encryption_key_path`, `theme_color`, `vpn_restricted`)
- [x] CLI override flags (`--bind`, `--port`, `--db-path`, `--key-file`, `--theme-color`, `--vpn-restricted`, `--no-vpn-restricted`, `--non-interactive`, `--reconfigure`)
- [x] Interactive onboarding prompts with theme preset picker (`THEME_PRESETS` + hex)

### M2: Embedded Web Server & Security Hardening
- [x] Embedded `build/` static UI served by `bullastrator_web` without external Node runtime
- [x] Runtime `themeColor` injection into served HTML
- [x] Persistent `encryption.key` initialization for headless VMs
- [x] `vpn_restricted` IP middleware allowing loopback, RFC1918, IPv6 ULA/link-local, and `100.64.0.0/10` CGNAT
- [ ] Optional TLS / reverse-proxy `X-Forwarded-For` trust & `secure_cookies` config flag exposed in `config.json` / CLI

### M3: Signed Self-Updater & Release Packaging
- [x] `cli-latest.json` manifest check (`bullastrator update --check`) with custom `--manifest-url` / `--pubkey` overrides
- [x] SHA-256 + Minisign signature verification and atomic binary replacement
- [x] Release workflow (`build-cli` + `install.sh`) in `.github/workflows/release.yml`
- [ ] Live end-to-end verification of `install.sh` and `bullastrator update` against a tagged GitHub release
- [ ] Clean-room Linux VM validation (`systemd` unit, backup/restore of `bullastrator.db` + `encryption.key`)

## Verification

```bash
npm run build
cd crates
cargo test -p bullastrator-cli
```
