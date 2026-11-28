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
| Containers | Docker **and** Podman: list, create (ports, env, volumes, restart policy, CPU/RAM limits), start/stop/restart/pause/delete, live logs, open a terminal inside; images (pull/delete), volumes, networks |
| Virtual machines | Create from ISO or cloud image (cloud-init + SSH key injection), UEFI or BIOS, start/shutdown/reboot/force stop, console (virt-viewer), snapshots (take/revert/delete), clone, autostart, delete with disks |
| Storage & network | Drives with usage, network interfaces with addresses and traffic |
| Services | All systemd services: start/stop/restart/reload, enable/disable at boot |
| Logs | systemd journal with service, level and text filters, live tail |
| App | Windows 11 shell (custom title bar, Mica surfaces, nav pane), light/dark/system theme, command palette (Ctrl+K), toasts, host terminal |

Put ISO and cloud images (`.iso`, `.qcow2`, `.img`) in `/var/lib/techomato/isos`.

## Roadmap

1. ~~Foundation, monitoring, containers, VMs, services, logs~~
2. App hosting: Git deployments, builds, domains, Traefik + automatic HTTPS
3. Managed databases: PostgreSQL, MySQL/MariaDB, MongoDB, Redis
4. Backups (Restic), storage (LVM, NFS/SMB, S3), firewall (nftables), WireGuard VPN
5. Users, roles, projects and quotas, REST API keys, CLI, scheduled tasks and alerts
6. Remote desktop (RDP), multiple servers and clustering, load balancing, one-click app catalog

## Development

Core and the app also build on Windows/macOS for UI work: Core then listens on `127.0.0.1:7878` instead of the socket.

```bash
cd core && cargo run                # Core
cd desktop && npm install && npx tauri dev   # desktop app
cd desktop && npm run dev           # or just the UI in a browser (proxied to Core)
```

Tests: `cargo test` in `core/` and `desktop/src-tauri/`.

## API

| Method | Path | |
|---|---|---|
| GET | `/api/health` | version |
| GET | `/api/system/info` \| `metrics` \| `history` \| `processes` | host facts and live metrics |
| GET/POST | `/api/containers?engine=docker\|podman` | list / create |
| POST | `/api/containers/{id}/{start\|stop\|restart\|pause\|unpause\|kill\|remove}` | |
| GET | `/api/containers/{id}/logs` \| `inspect` | |
| GET/POST, DELETE | `/api/images`, `/api/images/{id}` | list / pull, delete |
| GET | `/api/volumes`, `/api/networks` | |
| GET/POST | `/api/vms` | list / create |
| POST | `/api/vms/{name}/{start\|shutdown\|reboot\|suspend\|resume\|force-stop\|autostart-on\|autostart-off\|delete}` | |
| POST | `/api/vms/{name}/clone` | `{ "name": "…" }` |
| GET / POST | `/api/vms/{name}/snapshots`, `/api/vms/{name}/snapshots/{snap}/{create\|revert\|delete}` | |
| GET | `/api/vms/isos`, `/api/vms/os-variants` | |
| GET / POST | `/api/services`, `/api/services/{unit}/{start\|stop\|restart\|reload\|enable\|disable}` | |
| GET | `/api/logs?unit=&priority=&grep=&lines=` | journal |

Example: `curl --unix-socket /run/techomato/core.sock http://core/api/system/metrics`

## License

MIT © Koushik Mallik
