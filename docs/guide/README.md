# Techomato Cloud user guide

The same text as the **Help** page in the app. Screenshots show made-up sample data.

- [Getting started](start.md) — Techomato Cloud turns an Ubuntu 24.04 computer into your own private cloud.
- [Home](home.md) — The overview: is the server healthy, what is running on it and what happened recently.
- [Monitor](monitor.md) — A Task Manager for the server: live graphs, every temperature sensor, each core, drive and network interface, history for up to 30 days and the running processes.
- [Apps](apps.md) — Host websites, APIs and workers straight from Git, a ZIP file, a folder or a Docker image — like Render or Heroku on your own server.
- [App catalog](catalog.md) — One-click installs of popular self-hosted software.
- [Catalog: Jellyfin (media)](catalog-jellyfin.md) — Your own streaming service: watch your films and series and play your music in a browser, on phones and on TVs.
- [Catalog: Nextcloud (files and calendar)](catalog-nextcloud.md) — Your own cloud drive with calendar and contacts.
- [Catalog: Gitea (Git hosting)](catalog-gitea.md) — Host your own Git repositories with pull requests and issues.
- [Catalog: Vaultwarden (passwords)](catalog-vaultwarden.md) — A password manager server that works with the official Bitwarden browser extensions and phone apps.
- [Catalog: Syncthing (file sync)](catalog-syncthing.md) — Keeps folders identical on this server, laptops and phones, directly between your devices.
- [Catalog: Home Assistant (smart home)](catalog-homeassistant.md) — Controls and automates smart-home devices.
- [Catalog: n8n (automation)](catalog-n8n.md) — Build automations by connecting services in a visual editor.
- [Catalog: LiveKit (video calls)](catalog-livekit.md) — A video, audio and screen-sharing server for applications you build.
- [Databases](databases.md) — Managed PostgreSQL, MySQL, MariaDB, MongoDB and Redis.
- [Containers](containers.md) — Docker and Podman management: containers, images, volumes, networks, Compose projects, private registries, image updates and container backups.
- [Virtual machines](vms.md) — Run full operating systems (Linux, Windows…) with KVM.
- [Server storage](storage.md) — See every drive and disk and its health, manage LVM volumes, check software RAID and view network interfaces.
- [File shares](shares.md) — Share folders on this server with Windows, macOS and Linux computers on your network or VPN.
- [Object storage (S3)](s3.md) — An S3-compatible object store on this server for apps, backups and S3 tools.
- [Files](files.md) — A file manager for the server: browse folders and create, edit, rename and delete files.
- [Network: internet, domains and HTTPS](network.md) — Everything needed to make your services reachable: checking your connection over IPv4 and IPv6, opening ports, the HTTPS proxy, domains and DNS records, and Cloudflare Tunnel when ports cannot be opened.
- [Firewall](firewall.md) — Control which ports of the server are open.
- [VPN (WireGuard)](vpn.md) — Reach the server and its private services safely from anywhere, as if you were at home.
- [Remote desktop](rdp.md) — Use the Ubuntu server's graphical desktop from Windows Remote Desktop, Remmina or any RDP app.
- [Load balancers](balancers.md) — Spread traffic over several servers, VMs or containers, with health checks, HTTPS, sticky sessions and rate limiting.
- [Security](security.md) — Blocked brute-force attempts, SSH settings, pending Ubuntu security updates and a vulnerability scan for container images.
- [Backups](backups.md) — Encrypted, incremental backups of the server with restic — to a local disk, another server or cloud storage.
- [Automation](automation.md) — Scheduled tasks and alerts: backups, redeploys, restarts, VM start and stop, updates, uptime checks and warnings when CPU, memory or disk run high, with webhook and email notifications.
- [Services](services.md) — The background services (systemd units) on Ubuntu: Docker, SSH, Samba, the VPN and everything else.
- [Logs](logs.md) — The system journal: messages from every service on the server, searchable and live.
- [System](system.md) — Keep Techomato Cloud up to date, repair or roll back an installation, and set up email for alerts.
- [Settings, users and security](settings.md) — Theme, who may use the server and with which role, two-step verification, API keys for scripts and remote access, sign-in history and the audit log.
- [Windows and Android apps](remote-apps.md) — Manage your server from a Windows PC or an Android phone over your VPN, without remote desktop.
- [Troubleshooting](help.md) — Quick answers to the most common problems.

_Generated from `desktop/src/docs.ts` by `node docs/tools/guide.mjs`. Edit that file, not these pages._
