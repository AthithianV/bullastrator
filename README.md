# Bullastrator

### Aquarium of Queues

**A fast, native desktop application for managing, inspecting, and monitoring Redis & BullMQ queues.**

Bullastrator gives developers a powerful interface for working with BullMQ queues directly from their desktop — inspect jobs, search queues, manage failures, organize queues into workspaces, and perform bulk operations without digging through Redis manually.

Built with **Rust, Tauri, Svelte, TypeScript, Redis, and BullMQ**.

📖 **[Read the Architecture & Engineering Plans →](#-architecture--engineering-plans)**

---

## ✨ Why Bullastrator?

Working with BullMQ queues often means switching between Redis tools, application logs, dashboards, and custom scripts just to answer simple questions:

> - What's in this queue?
> - Why did this job fail?
> - Can I retry these 50 jobs?
> - Where are my delayed jobs?

Bullastrator brings those workflows into a single desktop application.

**Connect → Explore → Inspect → Manage.**

---

## 🚀 Features

### 🗂️ Queue Management

- Connect directly to Redis
- Browse all BullMQ queues from a tree-view sidebar
- Quickly search queues with `Ctrl + P`
- Organize related queues into folders
- Open multiple queues simultaneously using tabs

### 🔍 Job Inspection

- View jobs across all BullMQ states
- Browse jobs in a table-based interface
- Inspect complete job details
- View job payloads and metadata
- Inspect failed job information
- Search jobs within a queue

### ⚡ Job Operations

Perform operations on individual jobs or multiple jobs at once:

- Add jobs
- Update job data
- Delete jobs
- Bulk delete jobs
- Retry failed jobs
- Bulk retry failed jobs
- Promote delayed jobs
- Bulk promote delayed jobs

### 📊 Queue Monitoring

- Real-time queue monitoring
- Queue statistics and metrics
- Job state distribution
- Detailed job inspection

### 🖥️ Native Desktop Experience

Bullastrator is built as a native desktop application using **Tauri + Rust**.

That means:

- Lightweight desktop footprint
- Native OS integration
- Fast startup
- Direct Redis connectivity
- Cross-platform support

**Windows · macOS · Linux**

---

## 🛠️ Tech Stack

| Technology     | Purpose                                          |
| -------------- | ------------------------------------------------ |
| **Rust**       | Native backend & performance-critical operations |
| **Tauri**      | Desktop application framework                    |
| **Svelte**     | Frontend UI                                      |
| **TypeScript** | Type-safe frontend development                   |
| **Redis**      | Queue storage                                    |
| **BullMQ**     | Queue/job management                             |

---

## 📸 Screenshots

![No Connection](docs/screenshots/no_connections.png)
![Connection Dialog](docs/screenshots/connection_dialog.png)
![Job Inspector](docs/screenshots/jobs_data.png)
![Queue Dashboard Filter](docs/screenshots/job_filter.png)
![Job Error View](docs/screenshots/error_view.png)
![Job Error View](docs/screenshots/folder_view.png)
![Job Error View](docs/screenshots/folder_edit_view.png)

---

## 🎥 Demo

Watch Bullastrator in action:

**[Demo Video](https://www.youtube.com/watch?v=lWR9azwUais)**

---

## 🧑‍💻 Getting Started

### Self-Hosted Web Server (CLI)

Install the single binary and run interactive onboarding:

```bash
curl -fsSL https://github.com/AthithianV/bullastrator/releases/latest/download/install.sh | sh
bullastrator start
```

Manage the service with `bullastrator status`, `logs -f`, `restart`, `stop`, and `update`.

### Local Development

**Prerequisites:** [Node.js](https://nodejs.org/), [Rust](https://www.rust-lang.org/), Redis, and Tauri OS prerequisites.

```bash
git clone https://github.com/athithianv/bullastrator.git
cd bullastrator
npm install

# Run the desktop app
npm run tauri dev

# Or run the web API server (in crates/) alongside the frontend (npm run dev)
cd crates && cargo watch -c -x check -x 'run -p bullastrator-web'
```

**Build Web***
```bash
npm run build && cargo build --manifest-path crates/Cargo.toml --release -p bullastrator-cli
```

Connect to your Redis instance (default `127.0.0.1:6379`) from the app UI.

---

## 🗺️ Architecture & Engineering Plans

Bullastrator is under active development. The [`docs/`](docs/PLAN_0_GENERAL.md) directory documents the architectural trade-offs, system design decisions, and v1.0 roadmap:

| # | Plan | Focus | Status |
| --- | --- | --- | --- |
| 0 | [Overview](docs/PLAN_0_GENERAL.md) | Architecture map, principles, and v1.0 definition | Living |
| 1 | [Core & BullMQ Drivers](docs/PLAN_1_CORE_AND_DRIVERS.md) | Why Tauri, embedding BullMQ's Lua scripts in Rust, and Redis state | ✅ Done |
| 2 | [Storage & Security](docs/PLAN_2_STORAGE_AND_SECURITY.md) | Why SQLite, hashed sessions over JWTs, and AES-256-GCM key storage | ✅ Done |
| 3 | [Desktop Shell](docs/PLAN_3_DESKTOP_SHELL.md) | Direct Tauri IPC vs localhost HTTP and native OS integration | ✅ Done |
| 4 | [Web & RBAC](docs/PLAN_4_WEB_AND_RBAC.md) | Simplifying RBAC to two roles and embedding the SPA in Axum | ✅ Done |
| 5 | [Frontend UI](docs/PLAN_5_FRONTEND_UI.md) | One Svelte 5 bundle across Desktop & Web via runtime detection | ✅ Done |
| 6 | [CLI & Deployment](docs/PLAN_6_CLI_AND_DEPLOYMENT.md) | Single-binary self-hosting (`bullastrator_cli`) and signed updates | 🔄 In progress |
| 7 | [Granular Queue RBAC](docs/PLAN_7_GRANULAR_QUEUE_RBAC.md) | Bringing least-privilege permissions down to individual queues | ✅ Done |
| 8 | [Benchmarking](docs/PLAN_8_BENCHMARKING.md) | Runtime footprint, Redis/HTTP API load, microbenches, UI & soak tests | 📅 Planned |
| 9 | [OIDC & Session Revocation](docs/PLAN_9_OIDC_AND_SESSION_REVOCATION.md) | Single-provider pre-provisioned OIDC alongside local login, plus session revocation | 📅 Planned |
| 10 | [Flows & Scheduled Jobs](docs/PLAN_10_FLOWS_AND_SCHEDULED_JOBS.md) | BullMQ parent/child Flows and Job Schedulers / Repeatables | 📅 Planned |
| 11 | [Alerts](docs/PLAN_11_ALERTS.md) | Queue health rules, failure spikes, and notification channels | 📅 Planned |
| 12 | [MCP](docs/PLAN_12_MCP.md) | Read-first Model Context Protocol server for BullMQ queues | 📅 Planned |
| 13 | [AI Panel](docs/PLAN_13_AI_PANEL.md) | In-app AI assistant panel for queue triage and safe actions | 📅 Planned |
| 14 | [Worker Orchestration](docs/PLAN_14_WORKER_ORCHESTRATION.md) | Live worker discovery and queue lifecycle controls | 📅 Planned |
| 15 | [Testing & Release](docs/PLAN_15_TESTING_AND_RELEASE.md) | Testing with real SQLite & Redis and strict Rust CI | 📅 Planned |
| 16 | [Search & Monitoring](docs/PLAN_16_SEARCH_AND_MONITORING.md) | Post-v1.0 cross-queue search, metrics sampling, and audit logs | 👉 Todo |

See also [Inspiration & Prior Art](docs/INSPIRATION.md).

---

## 🤝 Contributing

Contributions are welcome!

If you have an idea, bug report, feature request, or improvement:

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Test your changes
5. Open a pull request

Please read the contribution guidelines before submitting a PR.

---

## 💡 Feature Requests

Have an idea for Bullastrator?

Open a GitHub issue and describe:

- The problem you're trying to solve
- Your proposed solution
- Why the feature would be useful
- Any examples or references

---

## 🔒 Security

If you discover a security vulnerability, please **do not open a public issue**.

Instead, follow the security reporting instructions in `SECURITY.md`.

---

## 📄 License

This project is licensed under the **MIT License**.

See [`LICENSE`](LICENSE) for details.

---

## ⭐ Support

If Bullastrator is useful to you, consider giving the project a ⭐ on GitHub.

It helps the project get discovered and motivates further development.

---

<div align="center">

### Bullastrator

**Aquarium of Queues**

Built for developers who spend too much time inside their queues.

**Redis · BullMQ · Rust · Tauri · Svelte**

</div>
