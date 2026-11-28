# Techomato Cloud

Turn an Ubuntu 24.04 machine into a personal cloud, managed from a native desktop app with a Windows 11 style interface.

- **Techomato Core** (`core/`) — Rust service (Axum + Tokio) running as root. Monitors the host and drives Docker, Podman, libvirt/KVM and systemd.
- **Techomato Cloud Desktop** (`desktop/`) — Tauri 2 + React + TypeScript app using Fluent UI (Microsoft's Windows 11 design system). Runs on the same server's Ubuntu Desktop session.

The app talks to Core over the Unix socket `/run/techomato/core.sock` (mode `0660`, group `techomato`), so Core is never exposed on the network. Only local users in the `techomato` group can manage the server.

## Install (Ubuntu 24.04 with ubuntu-desktop)

```bash
git clone <this repo> && cd techomato-cloud
sudo ./install.sh
```

This builds both `.deb` packages, installs them, then runs `techomato-setup`, which:

1. Detects CPU, RAM, GPU and virtualization support
2. Installs Docker, Podman, QEMU/KVM, libvirt, virt-install and virt-viewer
3. Creates the `techomato` group and adds your user (plus `docker` and `libvirt`)
4. Enables and health-checks `techomato-core.service`

Log out and back in once, then open **Techomato Cloud** from the app grid. Run `sudo techomato-setup` again at any time to repair the installation.

## What works today

| Area | Features |
|---|---|
| Dashboard | Live CPU, memory, swap, network, disk I/O, storage, GPU and temperatures; 10-minute history; health alerts; hardware summary |
| Monitor | Per-core usage, GPU charts, searchable process list |
| Apps (PaaS) | Deploy from GitHub, GitLab, Bitbucket, any Git URL or local repo, or a Docker image. Builds with your Dockerfile or Cloud Native Buildpacks (Node.js, Python, Go, Java, PHP, Ruby, .NET). Push-to-deploy (polls the branch, no public webhook needed), build and deploy logs, deploy history, one-click rollback, environment variables and secrets, health checks, 1–20 load-balanced instances with zero-downtime swaps, CPU/RAM limits, production/staging/preview environments, monorepo root directory |
| Domains & HTTPS | Traefik reverse proxy, custom domains, automatic Let's Encrypt certificates with renewal, HTTP→HTTPS redirect, `<app>.localhost` for private apps, public IP / NAT / CGNAT detection, DNS checks per domain, Cloudflare Tunnel |
| Databases | PostgreSQL, MySQL, MariaDB, MongoDB, Redis: create, start/stop, generated credentials, connection strings, private networking or host/network exposure, users (read-write or read-only), dumps, restore/import, version switching, logs, usage |
| Containers | Docker **and** Podman: create (ports, env, volumes, restart policy, CPU/RAM limits), start/stop/restart/pause/delete, logs, terminal; images, volumes, networks |
| Virtual machines | KVM/QEMU via libvirt: ISO or cloud image (cloud-init + SSH key), UEFI or BIOS, console, snapshots, clone, autostart, delete |
| Storage | Drives, SMART health and temperature, LVM volume create/grow/snapshot (auto-mounted under `/srv`), software RAID status |
| Network | Firewall (ufw/nftables) with allow/deny/limit rules, WireGuard VPN with per-device configs, GNOME Remote Desktop (RDP) for the host desktop |
| Backups | Restic: encrypted, compressed, incremental; local, S3, B2, SFTP or REST destinations; databases dumped first; retention policy; verification; restore to a folder |
| Automation | Scheduled backups, database dumps, app redeploy/restart, VM start/shutdown, container restart; CPU/memory/disk threshold alerts; webhook notifications; run history |
| Access | Linux account → role (admin, operator, viewer) using socket peer credentials; secrets hidden from viewers; audit log of every change |
| App | Windows 11 shell (custom title bar, Mica surfaces, nav pane), light/dark/system theme, command palette (Ctrl+K), notification center + Ubuntu desktop notifications, host terminal |
| CLI | `techomato status \| apps \| deploy <app> \| logs <app> \| backup \| api GET /api/...` |

Put ISO and cloud images (`.iso`, `.qcow2`, `.img`) in `/var/lib/techomato/isos`.

## Not built yet

- Multiple servers and clustering (pairing, workload scheduling, VM migration, HA)
- Projects with members and quotas; MFA; remote API keys (today access is local-only by design)
- TCP load balancing to external backends, rate limiting
- NFS/SMB shares, S3-compatible object storage, GPU passthrough
- Background workers and cron jobs inside apps, per-PR preview deployments, one-click app catalog (media server, Git server, …)
- Signed update channel and automatic updates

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
```

## License

MIT © Koushik Mallik
