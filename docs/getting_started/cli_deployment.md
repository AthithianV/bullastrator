# Deploying Bullastrator with `bullastrator_cli`

`bullastrator` is a single binary that embeds the SvelteKit web UI and runs the Rust Axum API server, SQLite storage, and AES-256-GCM credential encryption.

## 1. Install on a VM

Install the latest release binary into `/usr/local/bin` (or `~/.local/bin` if `sudo` is unavailable):

```bash
curl -fsSL https://github.com/AthithianV/bullastrator/releases/latest/download/install.sh | sh
```

You can also customize the install location or pin a version:

```bash
curl -fsSL https://github.com/AthithianV/bullastrator/releases/latest/download/install.sh | sh -s -- --bin-dir "$HOME/.local/bin" --version v0.2.5
```

### Building from source (optional)

Build the SvelteKit static frontend first so `bullastrator-web` embeds the `build/` bundle into the binary, then compile `bullastrator-cli`:

```bash
npm ci
npm run build
cd crates
cargo build --release -p bullastrator-cli
```

The compiled binary is at `crates/target/release/bullastrator`.

## 2. First-Run Setup on the VM

Run:

```bash
bullastrator start
```

`bullastrator start` runs first-time onboarding if needed, then launches the server as a background service (returning your terminal prompt). Use the service management commands to inspect or control it:

```bash
bullastrator status
bullastrator logs -f
bullastrator restart
bullastrator stop
```

Pass `--foreground` (`-f`) to run in the foreground (for debugging or `systemd`).

On the first run (when no `config.json` exists), Bullastrator prompts for:

- **Bind address** (`127.0.0.1` for local / reverse-proxied access, `0.0.0.0` for direct VM access)
- **App port** (default `3000`)
- **SQLite database path** (default `~/.local/share/bullastrator/bullastrator.db`)
- **Encryption key file path** (defaults to `encryption.key` alongside `config.json`)
- **Theme color** (default `#00CADB`)
- **VPN / private network restriction** (restricts requests to loopback, RFC1918 private, and `100.64.0.0/10` CGNAT/VPN IPs)

By default, the embedded frontend sends API requests to the same origin.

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

## 3. Updating on a VM

Check whether a newer release is available:

```bash
bullastrator update --check
```

Download, verify SHA-256 + Minisign signature (using the embedded release public key), and atomically replace the installed `bullastrator` binary:

```bash
bullastrator update
# or if installed in /usr/local/bin:
sudo bullastrator update
```

If `bullastrator` is running in the background (or as a `systemd` service), restart it after updating:

```bash
bullastrator restart
# or if managed by systemd:
sudo systemctl restart bullastrator
```

You can point `bullastrator update` at a custom release manifest using `--manifest-url <URL>` or `BULLASTRATOR_RELEASE_MANIFEST_URL` (and `--pubkey <KEY>` or `BULLASTRATOR_UPDATE_PUBKEY` if using a fork keypair).

## 4. Encryption Key Persistence on Headless VMs

Headless Linux VMs typically lack an unlocked desktop keyring (`dbus-secret-service`), and Linux kernel keyrings (`keyutils`) are cleared on reboot. To prevent losing access to encrypted Redis passwords across restarts, `bullastrator` stores a 32-byte AES-256-GCM key in `encryption.key` (mode `0600`) next to `config.json`.

You can also supply the key via the `BULLASTRATOR_ENCRYPTION_KEY` environment variable (base64-encoded 32 bytes), which takes precedence over the key file. Back up `encryption.key` alongside `bullastrator.db`.

## 5. Running as a `systemd` Service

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
ExecStart=/usr/local/bin/bullastrator start --foreground --config /var/lib/bullastrator/config.json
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
