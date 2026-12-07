# Deploying Bullastrator with `bullastrator_cli`

`bullastrator` is a single binary that embeds the SvelteKit web UI and runs the Rust Axum API server, SQLite storage, and AES-256-GCM credential encryption.

## 1. Build the Binary

Build the SvelteKit static frontend first so `bullastrator-web` embeds the `build/` bundle into the binary, then compile `bullastrator-cli`:

```bash
npm ci
npm run build
cd crates
cargo build --release -p bullastrator-cli
```

The compiled binary is at `crates/target/release/bullastrator`.

## 2. First-Run Setup on the VM

Copy `bullastrator` to `/usr/local/bin/bullastrator` (or another directory in `$PATH`) and run:

```bash
bullastrator start
```

On the first run (when no `config.json` exists), Bullastrator prompts for:

- **Bind address** (`127.0.0.1` for local / reverse-proxied access, `0.0.0.0` for direct VM access)
- **App port** (default `3000`)
- **SQLite database path** (default `~/.local/share/bullastrator/bullastrator.db`)
- **Encryption key file path** (defaults to `encryption.key` alongside `config.json`)
- **Theme color** (default `#00CADB`)
- **VPN / private network restriction** (restricts requests to loopback, RFC1918 private, and `100.64.0.0/10` CGNAT/VPN IPs)
- **Secure cookies** (enable when served over HTTPS)

By default, the embedded frontend sends API requests to the same origin (`""`). If you need to point it at a separate API origin, pass `--backend-url <URL>`.

Choices are saved to `~/.config/bullastrator/config.json` (override with `--config <path>` or `BULLASTRATOR_CONFIG`).

To initialize configuration without starting the server, or to re-run prompts later:

```bash
bullastrator init
bullastrator start --reconfigure
bullastrator config
```

For automated provisioning, pass `--non-interactive` with flags:

```bash
bullastrator start --non-interactive \
  --bind 0.0.0.0 \
  --port 3000
```

## 3. Encryption Key Persistence on Headless VMs

Headless Linux VMs typically lack an unlocked desktop keyring (`dbus-secret-service`), and Linux kernel keyrings (`keyutils`) are cleared on reboot. To prevent losing access to encrypted Redis passwords across restarts, `bullastrator` stores a 32-byte AES-256-GCM key in `encryption.key` (mode `0600`) next to `config.json`.

You can also supply the key via the `BULLASTRATOR_ENCRYPTION_KEY` environment variable (base64-encoded 32 bytes), which takes precedence over the key file. Back up `encryption.key` alongside `bullastrator.db`.

## 4. Running as a `systemd` Service

Create a dedicated user and initialize config once:

```bash
sudo useradd --system --home /var/lib/bullastrator --create-home bullastrator
sudo -u bullastrator /usr/local/bin/bullastrator init \
  --config /var/lib/bullastrator/config.json \
  --db-path /var/lib/bullastrator/bullastrator.db \
  --key-file /var/lib/bullastrator/encryption.key \
  --bind 127.0.0.1 \
  --port 3000 \
  --non-interactive
```

Then create `/etc/systemd/system/bullastrator.service`:

```ini
[Unit]
Description=Bullastrator Web & API Server
After=network.target

[Service]
Type=simple
User=bullastrator
Group=bullastrator
ExecStart=/usr/local/bin/bullastrator start --config /var/lib/bullastrator/config.json
Restart=on-failure
RestartSec=5

[Install]
WantedBy=multi-user.target
```

Enable and start:

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now bullastrator
```
