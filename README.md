# Techomato Cloud

Turn an Ubuntu 24.04 machine into a personal cloud, managed from a native desktop app with a Windows 11 style interface.

- **Techomato Core** (`core/`) — Rust service (Axum + Tokio) running as root. Monitors the host and drives Docker, Podman, libvirt/KVM and systemd.
- **Techomato Cloud Desktop** (`desktop/`) — Tauri 2 + React + TypeScript app using Fluent UI (Microsoft's Windows 11 design system). Runs on the same server's Ubuntu Desktop session.

The app talks to Core over the Unix socket `/run/techomato/core.sock` (mode `0660`, group `techomato`), so Core is never exposed on the network. Only local users in the `techomato` group can manage the server.

## Install (Ubuntu 24.04 with ubuntu-desktop)

```bash
curl -fsSL https://koushikmallik-developer.github.io/techomato-cloud/install.sh | sudo bash
```

This adds the signed Techomato apt repository, installs the `techomato-core` and `techomato-cloud` packages, then runs `techomato-setup`, which:

1. Detects CPU, RAM, GPU and virtualization support
2. Installs Docker, Podman, QEMU/KVM, libvirt, virt-install and virt-viewer
3. Creates the `techomato` group and adds your user (plus `docker` and `libvirt`)
4. Enables and health-checks `techomato-core.service`

Log out and back in once, then open **Techomato Cloud** from the app grid. Run `sudo techomato-setup` again at any time to repair the installation.

## What works today

| Area | Features |
|---|---|
| Dashboard | Live CPU, memory, swap, network, disk I/O, storage, GPU and temperatures; 10-minute history; health alerts; hardware summary; recent activity timeline (changes, deploys, alerts) |
| Monitor | Per-core usage, GPU charts, searchable process list; 31 days of 1-minute history (24h / 7d / 30d charts); performance reports (averages, peaks, traffic, uptime %, failures) |
| Apps (PaaS) | Deploy from any Git URL, a Docker image, a ZIP/tarball (local or URL) or a folder. Pick the app type (Node.js, Python, Go, Java/Spring Boot, .NET/ASP.NET Core, PHP, Ruby, static site, your Dockerfile, a ready image or auto-detect); the form asks only what that type needs: version, install/build/start commands, output folder or web root. Push-to-deploy (branch polling) plus a per-app deploy webhook, build/deploy logs, history, one-click rollback, env vars and secrets, health checks, 1–20 load-balanced instances with zero-downtime swaps, CPU/RAM limits, background workers, cron jobs, branch preview environments, error grouping from logs |
| Domains & HTTPS | Traefik reverse proxy, custom domains, automatic Let's Encrypt certificates, HTTP→HTTPS redirect, `<app>.localhost` for private apps, public IP / NAT / double NAT / CGNAT detection (asks the router over UPnP), optional automatic router port forwarding over UPnP, one-click reachability test from the internet (check-host.net probes), DNS checks, Cloudflare Tunnel |
| Load balancing | HTTP/WebSocket and TCP balancers to any backends (other servers, VMs, containers), health checks with failover, sticky sessions, per-IP rate limiting, request/error counts |
| Databases | PostgreSQL, MySQL, MariaDB, MongoDB, Redis: create, credentials, connection strings, private or exposed, users (read-write/read-only), dumps, restore, version switching, logs; health metrics (connections, size, slow queries, cache, replication lag); TLS with a self-signed certificate when reachable from other computers; streaming read replicas for every engine (PostgreSQL, MySQL, MariaDB, MongoDB, Redis) with lag monitoring |
| Containers | Docker **and** Podman: create, start/stop/restart/pause/delete, logs, terminal; images, volumes, networks; docker-compose projects; private registry sign-in; image update checks and one-click update; container backup/restore (filesystem + volumes) |
| Virtual machines | KVM/QEMU via libvirt: ISO or cloud image (cloud-init + SSH key), UEFI or BIOS, console, snapshots, clone, templates, autostart; ISO library with download by URL; live CPU/memory/disk/network usage; GPU/PCI passthrough; live migration to another host |
| Storage | Drives, SMART health, LVM create/grow/snapshot (mounted under `/srv`), RAID status; NFS and SMB shares; S3-compatible object storage (Garage) with buckets, quotas and scoped keys |
| App catalog | One-click Jellyfin, Nextcloud, Gitea, Vaultwarden, Syncthing, Home Assistant and n8n: generated secrets, data in `/srv/apps`, port or domain with automatic HTTPS, managed as compose projects |
| Files | File manager: browse, edit text files, create, rename, delete (admins only) |
| Network | Firewall (ufw) rules that also cover Docker-published ports (internet traffic to containers needs an allow rule; Techomato adds them for websites, TCP balancers and public databases), WireGuard VPN with per-device configs, GNOME Remote Desktop (RDP) |
| Backups | Restic: encrypted, incremental; local, S3, B2, SFTP or REST; databases dumped first; retention; verification; restore |
| Automation | Scheduled backups, DB dumps, app redeploy/restart, VM start/shutdown, container restart, Ubuntu updates (apt upgrade), Techomato self-update; CPU/memory/disk alerts; uptime checks for URLs; webhook and email notifications; run history |
| System | Self-update from the signed apt repository with rollback to the five newest releases (or from Git with optional signed-tag enforcement), repair; fail2ban SSH protection and unbanning, SSH hardening checks, pending/security OS updates; Trivy image vulnerability scans; SMTP email setup |
| Access | Linux account → role (admin, operator, viewer) from socket peer credentials, Linux-group roles, TOTP two-step verification for changes, API keys for scripts/CI over a VPN-only remote API, sign-in history, audit log; secrets hidden from viewers; host folder mounts and compose files are admin-only |
| App | Windows 11 shell (custom title bar, Mica surfaces, nav pane), light/dark/system theme, global search across pages, apps, databases, containers and VMs (Ctrl+K), notification center + desktop notifications, offline mode with cached data, host terminal |
| CLI | `techomato status \| apps \| deploy <app> \| logs <app> \| backup \| api GET /api/...` |

## Not built yet

- Multiple servers and clustering (pairing, cross-server scheduling, HA). VM migration between two libvirt hosts works.
- Projects with members and resource quotas
- Client SDKs (the HTTP API plus API keys is the integration surface)

## Development

Core and the app also build on Windows/macOS for UI work: Core then listens on `127.0.0.1:7878` instead of the socket.

```bash
cd core && cargo run                # Core
cd desktop && npm install && npx tauri dev   # desktop app
cd desktop && npm run dev           # or just the UI in a browser (proxied to Core)
```

Tests: `cargo test` in `core/` and `desktop/src-tauri/`. Type-check the Linux-only code from another OS with `cargo check --target x86_64-unknown-linux-gnu`.

## API

Everything the app does goes through Core's HTTP API on the Unix socket; routes are listed in [core/src/main.rs](core/src/main.rs).

```bash
curl --unix-socket /run/techomato/core.sock http://core/api/system/metrics
techomato api GET /api/apps
# from a VPN peer, with an API key (Settings → API keys, remote API on)
curl -H "Authorization: Bearer tc_..." http://10.88.0.1:7878/api/apps
# deploy webhook (shown on each app's page)
curl -X POST http://10.88.0.1:7878/api/hooks/deploy/<app>/<token>
```

Updates: System → Updates, `sudo techomato-update`, or a plain `sudo apt upgrade` — Core restarts itself on the new version. `sudo techomato-update --rollback <version>` goes back to any of the five newest releases.

From a source checkout instead: `sudo ./install.sh --source` builds both packages on the machine, and updates then build the newest Git tag (kept in `/var/lib/techomato/releases`). Create `/etc/techomato/require-signed` to only accept GPG-signed tags/commits.

## Releasing

Push a version tag; GitHub Actions does the rest:

```bash
git tag -s v0.2.0 -m "Techomato Cloud 0.2.0"
git push origin v0.2.0
```

The [Release workflow](.github/workflows/release.yml) takes the version from the tag, runs Core's tests, builds both `.deb` packages on Ubuntu 24.04, attaches them to a GitHub Release, and publishes the signed apt repository (newest five releases) on GitHub Pages. Servers see the update within an hour.

One-time setup:

1. Create a signing key without a passphrase, used only for the repository:
   `gpg --batch --passphrase '' --quick-gen-key "Techomato Cloud packages" ed25519 sign never`
2. Add the private key as the repository secret **APT_SIGNING_KEY**:
   `gpg --armor --export-secret-keys "Techomato Cloud packages"` → Settings → Secrets and variables → Actions.
3. Settings → Pages → Source: **GitHub Actions**.

Keep a backup of the key: losing it means every server must import a new one.

## License

MIT © Koushik Mallik
