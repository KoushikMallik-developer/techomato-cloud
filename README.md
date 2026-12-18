<p align="center">
  <img src="docs/images/banner.png" alt="Techomato Cloud — your own cloud on your own hardware" width="100%">
</p>

<p align="center">
  <a href="https://github.com/KoushikMallik-developer/techomato-cloud/releases/latest"><img src="https://img.shields.io/github/v/release/KoushikMallik-developer/techomato-cloud?label=release&color=c8381f" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Ubuntu-24.04_LTS-e95420?logo=ubuntu&logoColor=white" alt="Ubuntu 24.04">
  <img src="https://img.shields.io/badge/server-x86__64-555" alt="Server: x86_64">
  <img src="https://img.shields.io/badge/Windows_app-x64-0078d4" alt="Windows app, x64">
  <img src="https://img.shields.io/badge/Android_app-7.0%2B-3ddc84?logo=android&logoColor=white" alt="Android app, Android 7.0 or newer">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

**Techomato Cloud** turns a computer running Ubuntu 24.04 into your own private cloud: Render, Heroku and Proxmox in one place, on hardware you own, without a monthly bill and without your data leaving your home or office.

<p align="center"><img src="docs/images/guide/home.webp" alt="The Home page: server health, what needs attention, what is running and recent activity" width="90%"></p>

## Features

| | |
|---|---|
| 🚀 **Apps** | Deploy websites, APIs and workers from Git, a ZIP, a folder or a Docker image. Automatic HTTPS, safe deploys and one-click rollback. |
| 🧩 **App catalog** | Nextcloud, Jellyfin, Gitea, Vaultwarden, Syncthing, Home Assistant, n8n and LiveKit. |
| 🗄️ **Databases** | PostgreSQL, MySQL, MariaDB, MongoDB and Redis, with backups, users and replicas. |
| 📦 **Containers and VMs** | Docker, Podman and Compose. KVM virtual machines with console, snapshots and GPU passthrough. |
| 💾 **Storage** | Disks, LVM and RAID, SMB and NFS file shares, S3-compatible object storage, encrypted backups. |
| 🌐 **Networking** | Domains and DNS, firewall, WireGuard VPN, load balancers, IPv6 and Cloudflare Tunnel for CGNAT. |
| 📈 **Monitoring and automation** | Live graphs, history, alerts by email or webhook, scheduled tasks. |
| 🔐 **Security** | Roles, two-step verification, audit log, brute-force blocking, signed updates. |
| 💻 **Remote client apps** | Manage everything from a Windows PC or an Android phone over your VPN. |

## Screenshots

<table>
<tr>
<td width="50%"><img src="docs/images/guide/apps-overview.webp" alt="An app page with its status, traffic and containers" width="100%"><br><p align="center"><b>Apps from Git</b></p></td>
<td width="50%"><img src="docs/images/guide/catalog.webp" alt="The App catalog" width="100%"><br><p align="center"><b>One-click services</b></p></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/guide/monitor.webp" alt="Live graphs of CPU, memory, network and disks" width="100%"><br><p align="center"><b>Monitoring</b></p></td>
<td width="50%"><img src="docs/images/guide/databases.webp" alt="Managed databases" width="100%"><br><p align="center"><b>Databases</b></p></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/guide/vms.webp" alt="The list of virtual machines" width="100%"><br><p align="center"><b>Virtual machines</b></p></td>
<td width="50%"><img src="docs/images/guide/network-vpn.webp" alt="The VPN page with its devices" width="100%"><br><p align="center"><b>VPN and networking</b></p></td>
</tr>
</table>

## Windows and Android apps

Remote client apps for your server: every page, the terminals and the virtual machine screens. They reach the server only over your VPN, sign in with an API key, and carry the same version number as the server.

<p align="center"><img src="docs/images/guide/windows-app.webp" alt="The Windows app on the Home page" width="90%"></p>
<p align="center"><img src="docs/images/guide/android-app.webp" alt="The Android app: Home, the menu and the reboot confirmation" width="90%"></p>

### Prepare the server (once per device)

1. Open **Network → VPN**. The first time, set up the VPN: enter the server's public address and forward UDP port 51820 on your router. Behind CGNAT (your provider gives you no public IPv4 address), choose **Use IPv6** and allow that port in the router's IPv6 firewall.
2. Under **Add a device**, add the computer or phone. Its VPN configuration is shown only once.
3. Open **System → Settings → API keys**, switch on **Remote API** and create a key for that device. Keep it on screen until the device has it: it is shown once.

### Install on Windows

1. Install [WireGuard](https://www.wireguard.com/install/) on the computer and import the VPN configuration from the server.
2. From the [releases page](https://github.com/KoushikMallik-developer/techomato-cloud/releases), download `techomato-cloud-remote-client_…_windows-x64-setup.exe` and run it. Windows warns once because it is not code-signed: choose **More info**, then **Run anyway**.
3. Turn the VPN on, start Techomato Cloud, paste the key and click **Connect**.

### Install on Android

1. Install the WireGuard app on the phone and scan the VPN QR code from the server.
2. On the phone, download `techomato-cloud-remote-client_…_android.apk` from the [releases page](https://github.com/KoushikMallik-developer/techomato-cloud/releases) and open it. Android asks to allow installing apps from your browser: allow it.
3. Turn the VPN on, start Techomato Cloud, tap **Scan QR code** and point the camera at the key QR code. You can paste the key instead.

The phone app asks for your fingerprint or screen lock each time it opens, and again after 5 minutes in the background, so the phone needs a screen lock.

<details>
<summary><b>Updating, removing and keys</b></summary>

- Update the server first, under **System**. Then open **System → Updates & repair** in the app, click **Check for app updates** and **Install app update**. This needs the internet, not the VPN. The first time on Android, allow Techomato Cloud to install apps when the settings open, then try again.
- If the app shows **App … · server …**, the two have different versions: update the older one.
- Each device signs in with its own API key. The role of the key decides what it may do: Viewer, Operator or Admin.
- **System → Settings → Forget this server** removes the key and the saved pages from the device.
- A lost device: delete its key and its VPN device on the server.

</details>

<details>
<summary><b>Terminals and virtual machine screens</b></summary>

- The server terminal, a container terminal and a VM console open inside the app. The key must be an **Admin** key.
- First turn on **System → Settings → Two-step verification** in that app, right after creating an admin key, so nobody else who gets the key can set it up. Each open asks for a new code.
- On a phone, a row of buttons gives **Ctrl**, **Esc**, **Tab** and the arrows. On Windows, **Ctrl+Shift+C** copies and **Ctrl+Shift+V** pastes.
- Restarting or updating Core closes the terminal and stops what runs in it. Run long jobs inside `tmux`.
- A session with nothing happening for 30 minutes is closed.

</details>

<details>
<summary><b>If it does not connect</b></summary>

1. Turn the VPN on and check **Last handshake** under **Network → VPN** on the server.
2. Check that **Remote API** is on under **System → Settings → API keys**.
3. If the app asks for a key again, the old one was deleted: create a new one.

</details>

## Install

You need a 64-bit (x86_64) computer with **Ubuntu 24.04 LTS and a desktop**, at least 4 GB of RAM and 40 GB of disk, and virtualization enabled in the BIOS for VMs.

```bash
curl -fsSL https://koushikmallik-developer.github.io/techomato-cloud/install.sh | sudo bash
```

Log out and back in once, then open **Techomato Cloud** from the app grid. Updates arrive through **System → Updates & repair → Check for updates**.

## Uninstall

```bash
sudo apt remove techomato-core techomato-cloud
sudo rm /etc/apt/sources.list.d/techomato.list /usr/share/keyrings/techomato.gpg
# only if you published anything as "VPN only"
sudo rm -f /etc/systemd/system/docker.service.d/techomato-vpn.conf && sudo systemctl daemon-reload
# only if you set up the VPN; run it last, it disconnects you if you are connected through the VPN
sudo systemctl disable --now wg-quick@wg0
```

Your data stays where it is: settings in `/var/lib/techomato`, app data in `/srv`, and Docker containers, volumes and VMs untouched. Delete them yourself if you no longer need them.

## Documentation

- [User guide](docs/guide/README.md): every page, step by step. The app shows the same text under **Help**.
- [Troubleshooting](docs/guide/help.md)

Not available yet: multi-server clusters, projects with member quotas, macOS and iPhone apps, ARM servers.

## Built with

<p>
  <img src="https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Axum-000000" alt="Axum">
  <img src="https://img.shields.io/badge/Tokio-000000" alt="Tokio">
  <img src="https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri&logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/React-19-61dafb?logo=react&logoColor=black" alt="React 19">
  <img src="https://img.shields.io/badge/TypeScript-3178c6?logo=typescript&logoColor=white" alt="TypeScript">
  <img src="https://img.shields.io/badge/Docker-2496ed?logo=docker&logoColor=white" alt="Docker">
  <img src="https://img.shields.io/badge/Podman-892ca0?logo=podman&logoColor=white" alt="Podman">
  <img src="https://img.shields.io/badge/KVM%2Flibvirt-555?logo=linux&logoColor=white" alt="KVM and libvirt">
  <img src="https://img.shields.io/badge/Traefik-24a1c1?logo=traefikproxy&logoColor=white" alt="Traefik">
  <img src="https://img.shields.io/badge/WireGuard-88171a?logo=wireguard&logoColor=white" alt="WireGuard">
  <img src="https://img.shields.io/badge/restic-555" alt="restic">
</p>

## License

MIT © Koushik Mallik
