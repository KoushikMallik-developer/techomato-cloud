<p align="center">
  <img src="docs/images/banner.png" alt="Techomato Cloud — your own cloud on your own hardware" width="100%">
</p>

<p align="center">
  <a href="https://github.com/KoushikMallik-developer/techomato-cloud/releases/latest"><img src="https://img.shields.io/github/v/release/KoushikMallik-developer/techomato-cloud?label=release&color=c8381f" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Ubuntu-24.04_LTS-e95420?logo=ubuntu&logoColor=white" alt="Ubuntu 24.04">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

**Techomato Cloud** turns a computer running Ubuntu 24.04 into your own private cloud. You host websites and APIs from Git, run databases, containers and virtual machines, share storage, publish domains with HTTPS, connect over a VPN and keep encrypted backups — all from one desktop app, on hardware you own.

Think of it as Render, Heroku and Proxmox in one place, without a monthly bill and without your data leaving your home or office.

<p align="center"><img src="docs/images/guide/home.webp" alt="The Home page: server health, CPU, memory, storage and temperature at a glance, what is running and recent activity" width="90%"></p>

## Contents

- [What you need](#what-you-need)
- [Install](#install)
- [First steps](#first-steps)
- [A tour of the app](#a-tour-of-the-app)
- [Guides](#guides) — apps, catalog, databases, containers, VMs, storage, files, network, backups, automation, system, users
- [Make your apps reachable from the internet](#make-your-apps-reachable-from-the-internet)
- [Updates and rollback](#updates-and-rollback)
- [Command line and API](#command-line-and-api)
- [Troubleshooting](#troubleshooting)
- [Uninstall](#uninstall)
- [For developers](#for-developers)

## What you need

- A 64-bit (x86_64) computer you can dedicate as a server: an old PC, a mini PC or a rack server.
- **Ubuntu 24.04 LTS with a desktop.** Use Ubuntu Desktop, or Ubuntu Server plus `sudo apt install ubuntu-desktop`. The Techomato app runs on the server's own desktop; you can reach it from other computers with Remote Desktop.
- At least 4 GB of RAM and 40 GB of disk. More if you plan to run virtual machines.
- For virtual machines: virtualization turned on in the BIOS (Intel VT-x or AMD-V).
- For public websites: a domain name and either a router where you can open ports 80 and 443, or a free Cloudflare account.

## Install

Open a terminal on the server and run:

```bash
curl -fsSL https://koushikmallik-developer.github.io/techomato-cloud/install.sh | sudo bash
```

This one command:

1. Adds the signed Techomato package source to Ubuntu, so future updates come through `apt`.
2. Installs **Techomato Core** (the background service that does the work) and **Techomato Cloud** (the desktop app).
3. Runs `techomato-setup`, which checks your hardware and installs Docker, Podman, KVM/libvirt, the firewall, WireGuard, restic and the other tools it needs.
4. Creates the `techomato` group and adds your user to it.

When it finishes, **log out and back in once** so your new group membership takes effect. `techomato-setup` runs again by itself after every update (watch it with `sudo journalctl -fu techomato-repair`, or under **System**); it adds what is missing and does not upgrade packages already installed. Run `sudo techomato-setup` yourself at any time to repair the installation.

## First steps

1. Open **Techomato Cloud** from the Ubuntu app grid.
2. Look at the top of the left menu. A green dot and **Core online** mean the app is connected to the server.
3. Open **Help** in the left menu. It is a complete, searchable guide inside the app, with step-by-step instructions for every page.
4. Recommended first settings:
   - **System → Email alerts**: set up email so alerts reach you.
   - **Backups**: choose where backups go and run the first one.
   - **Settings → Two-step verification**: protect changes with an authenticator app.
5. Deploy your first app: **Apps → New app** (see [Apps](#apps)).

Press **Ctrl+K** anywhere to search for a page, an app, a database, a container or a VM.

## A tour of the app

| Page | What you do there |
|---|---|
| **Home** | The overview: is the server healthy, what needs attention (failed deploys, unreachable ports, DNS, backups), what is running and recent activity. |
| **Monitor** | A task manager for the server: live graphs, every temperature sensor, per-core usage and speed, each drive and network interface, GPU, every process, and up to 31 days of history with reports. |
| **Apps** | Deploy websites, APIs and workers from Git, a ZIP file, a folder or a Docker image. |
| **App catalog** | Install Nextcloud, Jellyfin, Gitea, Vaultwarden, Syncthing, Home Assistant, n8n or LiveKit with one click. |
| **Databases** | Create PostgreSQL, MySQL, MariaDB, MongoDB and Redis databases with backups, users and replicas. |
| **Containers** | Manage Docker or Podman containers, images, volumes, networks, Compose projects and registries. |
| **Virtual machines** | Run Linux or Windows VMs with KVM: console, snapshots, clones, GPU passthrough. |
| **Server storage** | Disks and their health, LVM volumes, RAID and network interfaces. |
| **File shares** | Share folders with Windows, macOS and Linux over SMB and NFS. |
| **Object storage** | An S3-compatible store with buckets, access keys and quotas. |
| **Files** | Browse and edit files on the server (admins only). |
| **Network** | Domains and HTTPS, router port forwarding, firewall, VPN and remote desktop. |
| **Load balancers** | Spread traffic over several servers or containers, with health checks and failover. |
| **Security** | Blocked brute-force attempts, SSH settings, Ubuntu security updates and container vulnerability scans. |
| **Backups** | Encrypted backups to a disk, another server or the cloud, and restore. |
| **Automation** | Scheduled tasks and alerts, with webhook and email notifications. |
| **Services** | Start, stop and enable the server's background services. |
| **Logs** | Search the system log of every service. |
| **System** | Update Techomato, repair, roll back, and email alerts. |
| **Help** | The full user guide, inside the app. |
| **Settings** | Theme, users and roles, two-step verification, API keys and the audit log. |

**Terminal** at the bottom of the menu opens a shell on the server. The bell at the top right lists alerts and events.

## Guides

**Full user guide with screenshots:** [docs/guide](docs/guide/README.md) covers every page step by step, with a page for each App catalog service. The app shows the same text under **Help**. The sections below are the short version.

Button and field names below are written in **bold**, exactly as they appear in the app.

### Apps

Host your own code. Techomato builds it, runs it in containers behind a reverse proxy, gives it a domain with HTTPS and keeps the last five working versions so you can roll back.

<p align="center"><img src="docs/images/guide/apps-new.webp" alt="The New app form with the app type picker" width="80%"></p>

**Deploy an app**

1. Open **Apps** and click **New app**.
2. Enter a **Name** (lowercase letters, digits and dashes) and pick an **Environment**.
3. Pick the **App type**. Each type fills in sensible commands:

   | Type | For |
   |---|---|
   | Node.js | Express, Next.js, NestJS, Nuxt, Remix… |
   | Python | Django, FastAPI, Flask… |
   | Go, Java · Spring Boot, .NET · ASP.NET Core, Ruby | Built with the official toolchain for the version you choose |
   | PHP | Laravel, Symfony, WordPress — served by Apache; set the **Web root** |
   | Static site | React, Vue, Angular, Svelte builds or plain HTML; set the **Output folder** |
   | Dockerfile | Your own Dockerfile in the repository |
   | Docker image | A ready-made image from Docker Hub, GHCR or any registry |
   | Auto-detect | Uses a Dockerfile if there is one, otherwise Buildpacks |

4. Choose the **Source**:
   - **Git repository**: paste the **Repository URL** and set the **Branch**. For a private repository put a token in the URL: `https://<token>@github.com/you/app.git`. The token is hidden in logs and never stored in the built image.
   - **ZIP / tarball**: a `.zip` or `.tar.gz` under `/srv` on the server, or an `https://` link.
   - **Folder**: a folder under `/srv` on the server.
5. Check the **Install command**, **Build command** and **Start command**, and set the **Port** your app listens on.
6. Add **Environment variables and secrets**, one `KEY=value` per line. Settings the build needs (such as `VITE_API_URL`) go in **Build variables**; their values can be read in the built website or image, so put no secrets there.
7. Optionally add **Custom domains**, choose how they point here under **Point the domains at this server** (**IPv6**, **IPv4**, both, or by hand; the form shows the exact DNS record), and turn on **Automatic HTTPS**.
8. Click **Create and deploy**. Open the app to follow the build on the **Deploys** tab.

**Make an app VPN only**

Tick **VPN only** in the app's settings and only devices connected to this server's VPN can open it, from anywhere. Everyone else gets `403 Forbidden`.

1. Set up the VPN once under **Network → VPN** and add each phone or laptop. Behind CGNAT use **Use IPv6**, allow UDP 51820 to the server's IPv6 in the router's IPv6 firewall, and connect from a network that has IPv6.
2. In the app's settings enter a **Custom domain** (for example `admin.example.com`), tick **VPN only** and **Save**. The restriction applies at once.
3. Point the domain at the VPN address: an `A` record with value `10.88.0.1`, Cloudflare proxy **DNS only**. **Automatic DNS** creates it for you (unless you turn that off for the app); otherwise add it and delete other `A`/`AAAA` records of that name.
4. Switch the tunnel on and open `http://admin.example.com`.
5. Check the block from another computer on your network, without the VPN: `curl -i -H "Host: admin.example.com" http://SERVER_LAN_IP/` must answer `403`.

VPN only apps use HTTP unless you turn on **HTTPS over the VPN**: Let's Encrypt then checks a temporary DNS record instead of visiting the server. That needs a Cloudflare API token under **Network → Domains & DNS** (automatic record updates may stay off) and a domain in that Cloudflare account; the name appears in public certificate logs. Removing the token stops HTTPS over the VPN at once; saving or removing it restarts the web proxy for a few seconds. The VPN encrypts the traffic either way. If the name does not resolve (some routers block public names with private addresses), add `10.88.0.1 admin.example.com` to the computer's hosts file. The switch covers the app's domains, not a load balancer or custom port you point at the app yourself. Previews copy the setting when created; existing previews need it ticked too.

**Run and manage it**

- **Deploy** builds the newest code. With **Deploy automatically when the branch gets new commits** on, every push deploys by itself.
- **Restart**, **Stop** and **Start** control the app without rebuilding.
- **Overview**, the tab an app opens on, shows its status, CPU, memory and network use, requests and server errors (5xx) per second over the last hour, the live version, the deploy record, each container, and whether each domain points here. It refreshes every 5 seconds.
- **Deploys** lists every deploy with its log. Click the roll-back icon on an older one to go back instantly (the last five working versions are kept).
- **Runtime logs** and **Errors** show what the app prints and the errors it hits.
- **Instances** runs up to 20 copies with zero-downtime deploys. **CPU limit** and **Memory limit** keep one app from slowing the others.
- A new version takes traffic only once every copy answers; the old one then gets 30 seconds to finish and stop. To let an app shut down cleanly within that time, start it directly (`node server.js`) rather than through `npm start`, and avoid chained commands. Set a **Health check path** (for example `/health`) to require a successful answer on it, not just an open port.
- **Background workers** run extra processes such as queue consumers. **Cron jobs** run commands on a schedule.
- **Preview branch** builds another branch as a separate preview app.
- The **Deploy webhook** card shows a secret URL. A `POST` to it from your CI or Git host deploys the app.
- After changing **Settings**, click **Deploy** to apply.

### App catalog

One-click installs of popular self-hosted software: **Jellyfin** (media), **Nextcloud** (files and calendar), **Gitea** (Git hosting), **Vaultwarden** (passwords), **Syncthing** (file sync), **Home Assistant** (smart home), **n8n** (automation) and **LiveKit** (video calls).

1. Open **App catalog** and click a card.
2. Enter a **Name**, keep or change the **Port on this server**, and optionally add a **Domain** with **Automatic HTTPS**.
3. Click **Install**. The login details are shown, and **Credentials** under **Installed** shows and copies them later.

**Settings** under **Installed** changes the port, domain, HTTPS, DNS record, IPv4/IPv6 and VPN only afterwards; the service restarts and keeps its data and passwords. Environment variables, versions and volumes are edited in **Containers → Compose**.

**VPN only services** can be opened only by devices connected to this server's VPN.

1. Set up the VPN under **Network → VPN** and add each device.
2. Tick **VPN only** while installing, or later in the service's **Settings** (it restarts; data and passwords stay).
3. Without a domain, open `http://10.88.0.1:port`. With a domain, give it an `A` record to `10.88.0.1` (**DNS only**) and open `http://`, or turn on **HTTPS over the VPN** and open `https://`.
4. Switch the VPN off and try again: it must not open.

Not offered for Home Assistant and LiveKit. Vaultwarden works only over HTTPS, so for it VPN only needs a domain and **HTTPS over the VPN**. Compose projects you wrote yourself have no switch: publish their ports as `10.88.0.1:8080:80`. After removing **VPN only** from a service with a domain, check its DNS record: it may still point to `10.88.0.1`.

Installed apps are listed under **Installed** with their state, and **Start**, **Stop** and **Delete**. Data is kept in `/srv/apps/<name>`, also after deleting. Their **⋯** menu shows the logs, updates them to the latest version or deletes them.

### Databases

Managed PostgreSQL, MySQL, MariaDB, MongoDB and Redis.

1. Open **Databases** and click **New database**.
2. Enter a **Name**, choose the **Engine**, **Version** and an optional **Memory limit**.
3. By default only your apps can reach it. Tick **Reachable from this server's host** to connect from tools on the server, and **Also from other computers** only if you really need it.
4. Click **Create**. Copy the connection string from the card into your app's environment variables (for example `DATABASE_URL`).

**VPN only databases** can be reached from other computers only through the VPN; apps on this server use them as before.

1. Set up the VPN under **Network → VPN** and add each computer.
2. If the database is open to other computers and **requires** encryption, or has a read replica, first make encryption optional (then give apps the new **From apps** address) or remove the replica.
3. Tick **VPN only** when creating it, or click **Make VPN only** on its card. A running database restarts once; a stopped one stays stopped.
4. With the VPN on, connect using the **Over the VPN** address (`10.88.0.1` and the port). No DNS record or router rule for the database is needed.

The **⋯** menu on each database offers **Backups & restore…** (dumps with **Back up now** and **Restore**), **Logs**, **Health & replication** (connections, size, slow queries, replication lag), **Add read replica**, **Add user…**, **Switch to version …** and **Delete**. Turn on **TLS** to encrypt connections from other computers; **Copy certificate** gives you the certificate for clients. New public databases **require** encryption (apps on this server must use it too, with the **From apps** address shown, or the **Node.js apps** one for Node.js); older ones keep it optional until you click **Require**.

### Containers

Docker and Podman, side by side. Choose the **Container engine** at the top of the page.

- **Containers**: **New container** asks for an **Image**, **Name**, **Port mappings** (`8080:80`), **Environment variables**, **Volumes**, **Restart policy** and limits. Each row has **Start**, **Stop**, **Logs** and a **⋯** menu with **Restart**, **Open terminal**, **Update image**, **Back up** and **Delete**.
- **Images**, **Volumes**, **Networks**: pull, inspect and clean up.
- **Compose**: **New project**, paste your `compose.yaml` (and an optional `.env`), then **Save & deploy**.
- **Registries**: sign in to private registries such as `ghcr.io`.
- **Updates**: find containers with newer images and **Update** them.
- **Backups**: restore container backups made with **⋯ → Back up**.

### Virtual machines

KVM/QEMU virtual machines for Linux, Windows or anything else.

1. Under **ISO & cloud image library**, paste a link to an installer ISO or a cloud image and click **Download**.
2. Click **New VM**. Set the **Name**, **vCPUs**, **Memory (MB)** and **Disk (GB)**.
3. Under **Install from** choose **ISO installer**, or **Cloud image (cloud-init)** for a VM that is ready in seconds (paste your **SSH public key**).
4. Click **Create**, then **Console** to see the screen.

The **⋯** menu offers **Restart**, **Force stop**, **Snapshots…** (take and revert snapshots), **Clone…**, **Mark as template**, **GPU passthrough…**, **Move to another server** (live migration), **Enable autostart** and **Delete**.

### Storage

- **Physical disks** with SMART health, **Drives** and how full they are, **Software RAID** status and **Network interfaces**.
- **LVM volume groups**: **New volume**, **Resize** and **Snapshot**. New volumes are mounted under `/srv`.
- **File shares**: **New share** shares a folder with Windows and macOS (**SMB**) and Linux (**NFS**). Give SMB users a password with **SMB password**. On Windows open `\\server-ip\share-name`; on macOS use Finder → Go → Connect to Server → `smb://server-ip/share-name`.
- **Object storage (S3)**: **Turn on**, create a bucket with **New bucket**, then **New access key**. Works with any S3 tool or SDK. **Quota** limits a bucket's size.

### Files

A file manager for admins. Type a path into **Go to path…** or click through folders, click a file to edit it and **Save**, or use **New folder**, **New file**, rename and delete. It works as root, so be careful with system files.

### Network

<p align="center"><img src="docs/images/guide/network-internet.webp" alt="Network page, Internet &amp; HTTPS tab: connectivity, router port forwarding, custom ports and the test from the internet" width="80%"></p>

- **Internet & HTTPS**
  - **Connectivity** shows your server's address, your public IPv4 and IPv6, and whether your router has the public IPv4. **Check again** after changes.
  - **Router port forwarding**: turn on **Open ports on the router automatically (UPnP)** and Techomato opens and renews exactly the IPv4 ports it needs. For IPv6 it lists the ports to allow in the router's IPv6 firewall.
  - **Custom ports** opens a TCP or UDP port for a service you run yourself, in the firewall and on the router, over **IPv4, IPv6 or both**. The same choice is offered for catalog apps, TCP load balancers, public databases, object storage and containers you create; apps, HTTP load balancers and catalog apps with a domain choose their A / AAAA records. The VPN carries both inside the tunnel for devices added from now on. With Docker, publish the same number inside and outside (`7000:7000`).
  - **Test from the internet** checks from outside that your ports are really reachable, over IPv4 (through check-host.net) and IPv6 (through globalping.io).
  - **Reverse proxy & HTTPS**: enter your **Let's Encrypt email** for free certificates.
  - **Cloudflare Tunnel** publishes your apps without opening any ports. In Cloudflare Zero Trust create a tunnel, paste its token and **Connect**, then add a public hostname per domain with service **HTTP** and URL `techomato-traefik:80`. Turn **off** **Automatic HTTPS** in those apps: Cloudflare serves HTTPS, and the app's own redirect would loop ("too many redirects").
- **Domains & DNS**
  - Every domain your apps use, the exact DNS record it needs (IPv4 A or IPv6 AAAA) and whether it points here.
  - **Automatic DNS (Cloudflare)**: paste an API token (the steps are next to the box) and Techomato creates each record and keeps it on your current IP. It only changes records it created or that already point here; a name that points elsewhere is reported, not overwritten. Turn **Create and update DNS records automatically** off to manage records yourself and keep the token for certificates; each app and service can also be left to you.
- **Load balancers**: HTTP or TCP balancers to any backends, with health checks, HTTPS, sticky sessions and rate limits.
- **Firewall**: turn it on (SSH, web, RDP and VPN stay open) and add allow, deny, reject or limit rules by port and source. Rules from anywhere cover IPv4 and IPv6.
- **VPN**: **Set up VPN**, then **Add a device** for each phone or laptop, then scan the QR code with the WireGuard app (phones) or import the configuration text (computers). The server is then at `10.88.0.1` from anywhere. Behind CGNAT click **Use IPv6** before **Set up VPN**, allow UDP 51820 to the server's IPv6 in the router's IPv6 firewall, and connect from a network that has IPv6 (mobile data and hotspots usually do). To open something only over the VPN, tick **VPN only** on an app, catalog service or database.
- **Remote desktop**: set an **RDP username** and **RDP password**, click **Enable**, and connect with Windows Remote Desktop or any RDP app. Enabling opens port 3389 in the firewall; disabling closes it.

### Backups

Encrypted, deduplicated backups with restic.

1. Open **Backups** and fill in **Settings**:
   - **Repository**: a local path such as `/mnt/backup/techomato`, or `s3:…`, `b2:…`, `sftp:user@host:/path`, `rest:https://…`
   - **Encryption password**: **keep a copy somewhere safe**. Without it, backups cannot be restored.
   - **What to back up** and **Exclude**, one per line. Databases created on the **Databases** page are dumped first so their backups are consistent; the newest 14 dumps of each stay on the server. Virtual machines, container volumes and the databases inside catalog apps are copied while they run, so such a copy may not restore cleanly: stop them first for a backup you must rely on. Disks mounted inside the chosen folders are included.
   - **Storage credentials** for cloud destinations, and how many daily, weekly and monthly backups to keep.
2. Click **Save**, then **Back up now**.
3. To back up every night, add a **Back up the server (Restic)** task under **Automation**.
4. **Verify** checks the backups. **Restore** on a snapshot restores into a separate folder, so nothing is overwritten.

### Automation

Click **New task**, choose **What** should happen and how often:

- Backups of the server or one database
- Redeploy or restart an app, restart a container, start or shut down a VM
- Alerts when CPU, memory or disk cross a threshold
- **Uptime check** for any website or API
- Install Ubuntu updates, update Techomato Cloud

Add a **Webhook** (Slack, Discord, Teams…) and tick **Also email alerts and failures** to be told when something goes wrong. **Run now** tests a task.

### Services and Logs

- **Services** lists every systemd service. **Start**, **Stop**, and from **⋯**: **Restart**, **Reload configuration**, **Start at boot** and **Don't start at boot**.
- **Logs** searches the system journal. Filter by **Service**, words and **Minimum level** (it starts at **Warning and above**); **Live** shows new lines as they arrive.

### System

- **Updates & repair**: **Check for updates**, then **Install update** installs the newest Techomato release; **Repair** reinstalls the current one; **Roll back** returns to an earlier release. Ubuntu's own pending updates are listed too.
- **Email alerts**: your SMTP server and the default recipients, with **Send test email**. Each app (for failed deploys) and each Automation task can send to its own addresses instead. Emails are formatted (with a plain-text copy) and give the status, server, time, app or job name, and for failures the error, container state and last log lines, with known secrets masked. **Email me about everything** also emails successes: every change made in the app, deploys, backups and task runs (a task without its own email tick reports a repeated failure once), and any Docker container that crashes or restarts by itself (at most one email an hour per container).

### Security

IP addresses blocked for failed SSH logins (with **Unban**), your SSH settings with hardening advice, pending Ubuntu security updates, and a vulnerability scan for any container image.

### Users, roles and security

Everyone uses their own Ubuntu account. Their role decides what they can do:

| Role | Can |
|---|---|
| **Admin** | Everything, including users, firewall, files, backups and system settings |
| **Operator** | Deploy and manage apps, databases, containers and VMs; no update or backup tasks, no apps built from server files |
| **Viewer** | Look at everything; passwords and secrets stay hidden, including catalog **Credentials** |

**Add a person**

1. Give them an Ubuntu account on the server, and add it to the `techomato` group:
   ```bash
   sudo usermod -aG techomato their-username
   ```
   They log out and back in once.
2. In **Settings → Users & access**, enter their **Ubuntu username**, choose a **Role** and click **Add**.

Until you add anyone, every member of the `techomato` group is an admin. **Group roles** gives a whole Ubuntu group a role at once.

**Protect changes with two-step verification**: **Settings → Two-step verification → Set up**, add the secret to an authenticator app, enter the code and **Turn on**. Changes then ask for a code every 15 minutes; five wrong codes lock it for five minutes.

**History**: **Sign-in history** shows who connected and when; the **Audit log** records every change and who made it.

## Make your apps reachable from the internet

1. **Point your domain here.** At your domain registrar, create an **A record** for your domain with your public IP, or let **Automatic DNS** do it. **Network → Domains & DNS** shows the exact record and checks it for you.
2. **Open ports 80 and 443.** Turn on **Open ports on the router automatically (UPnP)**, or forward them by hand on your router to the server's local IP.
3. **Check it.** Click **Test from the internet**. Green means visitors can reach you.
4. **Add the domain to your app** with **Automatic HTTPS** on. A free certificate is issued and renewed automatically.

If **Connectivity** says **CGNAT** (common with Jio and Airtel), your internet provider shares your IPv4 address with other customers, so IPv4 ports cannot be opened. Two ways around it:

- **IPv6** (if **Connectivity** shows a **Public IPv6**):
  1. In the router's IPv6 firewall, allow inbound TCP 80 and 443 to the server's IPv6 address (Jio: **Security → Firewall → IPv6 Firewall Rules → Add new**, **Inbound**, **Allow Always**).
  2. In the app's settings choose **IPv6** under **Point the domains at this server**.
  3. In Cloudflare, add the **AAAA** record the form shows, **Proxied** (orange cloud), or let **Automatic DNS** add it. Set **SSL/TLS** to **Full**. Visitors with only IPv4 reach you through Cloudflare.
- **Cloudflare Tunnel**: no ports or firewall rules at all (see **Network** above).

Or ask your provider for a public IP.

## Updates and rollback

- **In the app**: **System → Check for updates**, then **Install update**. The server also checks by itself once an hour. Close and reopen the app afterwards to load the new version.
- **Automatically**: add an **Update Techomato Cloud** task under **Automation**.
- **From a terminal**: `sudo techomato-update`, or a normal `sudo apt upgrade`.
- **Go back**: **System → Roll back**, or `sudo techomato-update --rollback <version>`. The five newest releases are always available. When going back to a release without safe deploys, also run `sudo rm /etc/techomato/traefik/app-*.yaml` and deploy each app again.

Updates are signed; Ubuntu refuses packages that were tampered with. Your apps, databases and settings are not touched by an update or a rollback.

## Command line and API

The `techomato` command works on the server for members of the `techomato` group:

| Command | Does |
|---|---|
| `techomato status` | Core health and who you are |
| `techomato apps` / `databases` / `containers` / `vms` / `tasks` | Lists them |
| `techomato deploy <app>` / `restart <app>` / `logs <app>` | Deploys, restarts or shows logs of an app |
| `techomato rollback <app> <deploy-id>` | Rolls an app back |
| `techomato db-backup <database>` | Dumps a database now |
| `techomato vm <name> <start\|shutdown\|…>` | Controls a VM |
| `techomato backup` | Runs a server backup now |
| `techomato audit` | Shows the audit log |
| `techomato api GET /api/...` | Calls any API route |

Scripts and CI on other machines can use the same API over the VPN. Create a key in **Settings → API keys**, switch on **Remote API**, then:

```bash
curl -H "Authorization: Bearer tc_..." http://10.88.0.1:7878/api/apps
```

## Troubleshooting

| Problem | What to do |
|---|---|
| The app says **Core offline** | On the server run `sudo systemctl status techomato-core`. Start it with `sudo systemctl start techomato-core`; `sudo journalctl -u techomato-core` shows why it stopped. `sudo techomato-setup` repairs the installation. |
| "Cannot reach Techomato Core" for a new user | They are not in the `techomato` group yet: `sudo usermod -aG techomato <name>`, then log out and back in. |
| My domain does not open | Check **Points here** under **Network → Domains & DNS**, run **Test from the internet** (Internet & HTTPS tab), and make sure the app is running. |
| An app shows **Bad Gateway** | Nothing answers on the app's **Port**. Set **Port** to the port the app prints when it starts, and make it listen on `0.0.0.0`, not `localhost`. React and Vite frontends belong in the **Static site** type (`npm run build`, output `dist`). |
| After a power cut | Everything starts again by itself once the server boots, except virtual machines without **Autostart**. Set **Restore on AC Power Loss** to **Power On** in the BIOS so the server boots when power returns. If the router got a new IPv6 range, update its IPv6 firewall rules. |
| A deploy failed | Open the deploy's log on the app's **Deploys** tab; the last lines say why. The previous version keeps running. |
| "Not allowed" | Your role does not allow that action. Ask an admin. |
| "Enter your authenticator code" | Two-step verification is on. Enter the current code from your authenticator app; check the phone's clock if codes keep failing. |
| A VPN only app or service shows **403 Forbidden** with the VPN on | Its name must point to `10.88.0.1` with the Cloudflare proxy off (grey cloud). Use `https://` only with **HTTPS over the VPN** on. |
| A VPN only name is not found | Some routers block public names that point to private addresses. Add `10.88.0.1 your.domain` to the computer's hosts file. |
| Nothing at `10.88.0.1` answers | Turn the tunnel on and check **Last handshake** under **Network → VPN**. With no handshake, check the router's rule for UDP 51820. |
| No longer VPN only, but the domain still does not open | Its DNS record may still point to `10.88.0.1`. Change it to the server's public address. |
| The disk is full | Delete unused images under **Containers → Images**, old VM snapshots and ISOs, and old database backups. |

The in-app **Help** page has more answers and a step-by-step guide for every feature.

## Uninstall

```bash
sudo apt remove techomato-core techomato-cloud
sudo rm /etc/apt/sources.list.d/techomato.list /usr/share/keyrings/techomato.gpg
# only if you used VPN only
sudo rm -f /etc/systemd/system/docker.service.d/techomato-vpn.conf && sudo systemctl daemon-reload
```

Your data stays where it is: settings in `/var/lib/techomato`, app data in `/srv`, and Docker containers, volumes and VMs untouched. Delete them yourself if you no longer need them.

## Not available yet

- Managing several servers as one cluster (moving a VM to another server already works).
- Projects with members and resource quotas.
- Desktop apps for Windows and macOS that manage a remote server.
- ARM servers (Raspberry Pi and similar).

## For developers

<details>
<summary>Build from source, run locally, and publish a release</summary>

**How it is built.** **Techomato Core** (`core/`) is a Rust service (Axum + Tokio) running as root; it drives Docker, Podman, libvirt/KVM, Traefik, restic and systemd. **Techomato Cloud** (`desktop/`) is a Tauri 2 + React + TypeScript app using Fluent UI. The app talks to Core over the Unix socket `/run/techomato/core.sock` (mode `0660`, group `techomato`), so Core is never exposed on the network unless you turn on the VPN-only remote API.

**Install from a source checkout** (builds both packages on the machine):

```bash
git clone https://github.com/KoushikMallik-developer/techomato-cloud.git && cd techomato-cloud
sudo ./install.sh --source
```

Updates then build the newest Git tag. Create `/etc/techomato/require-signed` to accept only GPG-signed tags.

**Develop** (Core and the UI also run on Windows and macOS; Core then listens on `127.0.0.1:7878`):

```bash
cd core && cargo run                          # Core
cd desktop && npm install && npx tauri dev    # desktop app
cd desktop && npm run dev                     # or just the UI in a browser
```

Tests: `cargo test` in `core/`. Type-check the Linux-only code from another OS with `cargo check --target x86_64-unknown-linux-gnu`. All API routes are listed in [core/src/main.rs](core/src/main.rs).

**Release.** Push a version tag and GitHub Actions does the rest:

```bash
git tag -s v0.2.0 -m "Techomato Cloud 0.2.0"
git push origin v0.2.0
```

The [Release workflow](.github/workflows/release.yml) takes the version from the tag, runs Core's tests, builds both `.deb` packages on Ubuntu 24.04, attaches them to a GitHub Release and publishes the signed apt repository (newest five releases) on GitHub Pages. Servers see the update within an hour.

One-time setup:

1. Create a signing key without a passphrase, used only for the repository:
   `gpg --batch --passphrase '' --quick-gen-key "Techomato Cloud packages" ed25519 sign never`
2. Add the private key as the repository secret **APT_SIGNING_KEY**:
   `gpg --armor --export-secret-keys "Techomato Cloud packages"` → Settings → Secrets and variables → Actions.
3. Settings → Pages → Source: **GitHub Actions**.

Keep a backup of the key: losing it means every server must import a new one.

</details>

**Documentation.** Edit `desktop/src/docs.ts` (the in-app Help), then run `node docs/tools/guide.mjs` to rebuild `docs/guide/`; add `--check` to verify it is current and every screenshot is used. `node docs/tools/screenshots.mjs [name]` retakes the screenshots from the real UI with made-up data (needs Node 22+ and Chrome).

## License

MIT © Koushik Mallik
