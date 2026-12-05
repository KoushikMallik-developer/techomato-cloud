// User guide shown on the Help page. **text** renders bold (button and field names as they appear in the app).

export type DocSection = { title: string; text?: string; steps?: string[]; tips?: string[] }
export type DocTopic = { id: string; title: string; page?: string; summary: string; sections: DocSection[] }

export const DOCS: DocTopic[] = [
  {
    id: 'start', title: 'Getting started',
    summary: 'Techomato Cloud turns an Ubuntu Server 24.04 computer into your own private cloud. From this app you host websites and APIs, run databases, containers and virtual machines, manage disks, domains, firewall, VPN and backups — all on your own hardware.',
    sections: [
      { title: 'How it fits together', text: 'Two parts work together. **Techomato Core** is a background service on the server that does the actual work (it runs Docker, libvirt, Traefik, restic and so on). **Techomato Cloud Desktop** — this app — is the control panel. Every button you press here sends a request to Core.' },
      { title: 'Install on the server', steps: [
        'Install Ubuntu 24.04 LTS with a desktop on the computer you want to use as your server: Ubuntu Desktop, or Ubuntu Server plus sudo apt install ubuntu-desktop. This app runs on that desktop.',
        'On the server run: curl -fsSL https://koushikmallik-developer.github.io/techomato-cloud/install.sh | sudo bash. It adds the Techomato package source, installs Core and the desktop app, then runs techomato-setup, which installs Docker, Podman, KVM, the reverse proxy and the other tools.',
        'Log out and back in once, then open **Techomato Cloud** from the app grid. Run sudo techomato-setup again at any time to repair the installation.',
        'The app connects to Core by itself. The dot next to the logo turns green and shows **Core online** when the app is connected.',
      ] },
      { title: 'Finding your way around', steps: [
        'The menu on the left lists every area of the app. Click a name to open that page.',
        'Press **Ctrl+K**, or click the search box at the top, to open the command palette. Type a page name or a thing you want to do (for example "firewall" or "postgres") and press **Enter**.',
        'Click **Terminal** at the bottom of the menu to open a shell on the server.',
        'Click the bell at the top right to see recent alerts and events. The red number shows how many are unread.',
        'In a narrow window the menu shrinks to icons. Hover or tab to an icon to see its name.',
      ] },
      { title: 'Who can do what (roles)', text: 'Every person signs in with their Ubuntu account. Their role decides what they can do.', tips: [
        '**Admin** — full control, including users, firewall, files, backups, system updates and settings.',
        '**Operator** — can deploy and manage apps, databases, containers and VMs, but cannot change system-level settings, run update or backup tasks, or build apps from files on this server.',
        '**Viewer** — read-only. Passwords and secrets are hidden.',
        'Only members of the techomato Linux group can connect at all. The installer adds the user who installed it. With no users configured, every member of that group is an admin; add users under **Settings → Users & access** to give them other roles.',
      ] },
      { title: 'Status messages', tips: [
        'Green messages at the bottom of the window confirm that an action worked.',
        'Red bars show an error with the reason. Many have a **Retry** button.',
        'Actions that delete or overwrite something always ask you to confirm first.',
      ] },
    ],
  },
  {
    id: 'home', title: 'Home', page: 'home',
    summary: 'The Home page is a dashboard: the health of the server at a glance and what happened recently.',
    sections: [
      { title: 'What you see', tips: [
        'Live graphs for **CPU**, **Memory**, **Network**, **Disk I/O** and **Swap**. They update every few seconds.',
        '**Workloads** — how many containers and virtual machines are running.',
        '**CPU temperature** — shown when the server has a sensor ("No sensor" otherwise).',
        '**Hardware** — processor, memory and GPUs detected in the server.',
        'The activity list at the bottom shows recent deploys, backups, alerts and other events.',
      ] },
      { title: 'Warnings', text: 'If memory goes above 90%, a warning appears at the top of the page. Look at **Monitor** to find which process uses the most. For disk space and CPU alerts, add tasks under **Automation**.' },
    ],
  },
  {
    id: 'monitor', title: 'Monitor', page: 'monitor',
    summary: 'A Task Manager for the server: live performance graphs, every running process, and history going back weeks.',
    sections: [
      { title: 'Live performance', tips: [
        'The **CPU** graph shows total usage; **Logical processors** shows each core separately.',
        'The **Memory** and **Network** graphs show usage and download/upload speed.',
      ] },
      { title: 'Find a process', steps: [
        'Open **Monitor**.',
        'Type part of a name into **Filter processes** (for example "postgres").',
        'Each row shows the process **Name**, **PID**, **CPU**, **Memory** and **User ID**.',
      ] },
      { title: 'History and reports', steps: [
        'Scroll down to the history section.',
        'Pick a time range from the tabs (for example the last day or week).',
        'The graphs show **CPU**, **Memory**, **Root disk used** and **Network in** over that range.',
        'The **Report** card sums up averages and peaks for the chosen range — useful to decide if the server needs more RAM or disk.',
        '**Reset stats** starts the report figures (such as the peaks and **Hottest CPU**) again from now, on this computer. Nothing is deleted and the graphs keep their history; **Show whole period** brings the old figures back.',
      ] },
    ],
  },
  {
    id: 'apps', title: 'Apps', page: 'apps',
    summary: 'Host websites, APIs and workers straight from Git, a ZIP file, a folder or a Docker image — like Render or Heroku on your own server. Techomato builds the app, runs it in containers, gives it a domain with HTTPS and keeps its deploy history so you can roll back.',
    sections: [
      { title: 'Create your first app', steps: [
        'Open **Apps** and click **New app**.',
        'Enter a **Name** (lowercase letters, digits and dashes). It becomes part of the container name.',
        'Choose an **Environment** (production, staging, preview or development). This is a label to keep things organised.',
        'Pick an **App type** (see the list below). Use the arrow keys or click a card. Each type fills in sensible commands for you.',
        'Choose a **Source**: **Git repository**, **ZIP / tarball** or **Folder** (the Docker image type uses an **Image** instead).',
        'For Git: paste the **Repository URL**, set the **Branch**, and if your app lives in a sub-folder of the repo, set **Root directory**. Keep **Deploy automatically when the branch gets new commits** on to redeploy on every push.',
        'Check the **Install command**, **Build command** and **Start command** for your type and adjust if your project is different.',
        'Set the **Port** your app listens on inside the container (for example 3000 for Node.js).',
        'Optionally add **Custom domains** and turn on **Automatic HTTPS** (see "Domains and HTTPS" below).',
        'Add **Environment variables and secrets** (one KEY=value per line), for example DATABASE_URL.',
        'Settings the build needs, such as VITE_API_URL, go in **Build variables**. Their values can be read in the built website or image, so put no secrets there.',
        'Click **Save**. The first deploy starts right away. Open the app to watch it on the **Deploys** tab.',
      ] },
      { title: 'App types', tips: [
        '**Node.js** — Express, Next.js, NestJS, Nuxt, Remix…',
        '**Python** — Django, FastAPI, Flask…',
        '**Go**, **Java · Spring Boot**, **.NET · ASP.NET Core**, **Ruby** — built with the official toolchain for the version you pick.',
        '**PHP** — served by Apache. Set the **Web root** (for example public for Laravel). Hidden folders such as .git are blocked automatically.',
        '**Static site** — runs the build and serves the **Output folder** (for example dist) with a fast web server. Its logs show each visitor\'s real address, also through the Cloudflare proxy, and files under /.well-known/ (such as security.txt) are served while other dotfiles stay hidden.',
        'Every app gets the visitor\'s address in the **X-Forwarded-For** header (the first address in it), not the proxy\'s 172.x Docker address.',
        '**Dockerfile** — use your own Dockerfile; set its path in **Dockerfile**.',
        '**Docker image** — run a ready-made image such as nginx:latest; no build.',
        '**Auto-detect** — let buildpacks look at the code and choose.',
      ] },
      { title: 'Where the code comes from', tips: [
        '**Git repository** — public repos work as is. For a private repo, put a token in the URL (https://user:token@github.com/me/app.git). The token is hidden in logs and removed from the built image.',
        '**ZIP / tarball** — a .zip or .tar.gz under /srv (not /srv/apps) on the server, or an https:// link to download.',
        '**Folder** — a folder under /srv (not /srv/apps) on the server, copied at each deploy.',
      ] },
      { title: 'Domains and HTTPS', steps: [
        'In your domain registrar (or Cloudflare), create an **A record**: Name = the part before your main domain (app for app.example.com, @ for example.com), Value = your public IP, TTL Auto. **Network → Domains & DNS** shows the exact record for each domain and checks it for you.',
        'On Cloudflare, set the record\'s Proxy status to **DNS only** (grey cloud). Delete other A/AAAA records with the same name. www.example.com needs its own record and its own domain in the app.',
        'Behind CGNAT (Jio, Airtel: the router\'s WAN IPv4 differs from the Public IP) an A record cannot work. Pick **IPv6** under **Point the domains at this server** in the app\'s settings: an **AAAA** record to the server\'s IPv6, **Proxied** (orange cloud), Cloudflare **SSL/TLS** set to **Full**, and inbound TCP 80 and 443 allowed to that address in the router\'s IPv6 firewall.',
        'To skip the manual records: **Network → Domains & DNS → Automatic DNS (Cloudflare)**, paste an API token (Cloudflare → My Profile → API Tokens → Create Token → template **Edit zone DNS**). Techomato then creates the record each app asks for and updates it within 5 minutes when the IP address changes.',
        'Make sure ports 80 and 443 reach the server (see the **Network** topic: router port forwarding).',
        'In the app settings add the domain under **Custom domains**, pick the record type under **Point the domains at this server** (IPv6, IPv4, both, or managed by hand), and switch on **Automatic HTTPS**.',
        'Save. The reverse proxy requests a free Let\'s Encrypt certificate and redirects http:// to https://. It renews by itself.',
      ] },
      { title: 'Manage a running app', text: 'Click an app card to open its page.', tips: [
        '**Deploy** builds and starts the latest code now.',
        '**Restart**, **Stop** and **Start** control the app without rebuilding.',
        '**Settings** opens the same form as when you created it. After saving, click **Deploy** to apply the changes.',
        '**Overview** tab — the app at a glance: status, CPU, memory and network use, requests and server errors (5xx) per second over the last hour, the live version, deploy record, each container, and whether each domain points at this server. Updates every 5 seconds.',
        '**Deploys** tab — every deploy with its status and build log. Click the roll-back icon on an older deploy to go back to it instantly (no rebuild). The last five working versions are kept. To let an app shut down cleanly on deploys, start it directly (node server.js) rather than through npm start.',
        '**Runtime logs** — what the app prints while it runs.',
        '**Errors** — lines that look like errors or stack traces, gathered in one place.',
        '**Cron jobs** — scheduled commands; click **Last output** to see what the last run printed.',
        '**Delete app** removes the containers, build files and logs. Your Git repo is not touched.',
      ] },
      { title: 'Scaling and limits', tips: [
        '**Instances** runs several copies behind the proxy for more capacity and zero-downtime deploys.',
        '**CPU limit** (for example 1.5) and **Memory limit** (for example 512m) stop one app from slowing the whole server.',
        '**Health check path** (for example /health) — the new version only takes traffic once this path answers.',
      ] },
      { title: 'Workers and cron jobs', tips: [
        '**Background workers** run extra processes from the same image, such as a queue consumer. Give each a name, a command and a count.',
        '**Cron jobs** run a command on a schedule in a fresh container, for example a nightly cleanup script.',
      ] },
      { title: 'Preview a branch', steps: [
        'Open an app built from Git and click **Preview branch**.',
        'Enter the **Branch to preview** and click **Create preview**. A separate preview app is built from that branch.',
        'Delete the preview app when you are done with it.',
      ] },
      { title: 'Deploy from CI or GitHub (webhook)', steps: [
        'Open the app. The **Deploy webhook** card shows a secret path.',
        'Send an HTTP POST to that path from your CI pipeline or Git host. The app deploys.',
        'It works on the server itself, or over the VPN when the remote API is on (**Settings → API keys**). Keep the path secret — anyone with it can trigger deploys.',
      ] },
    ],
  },
  {
    id: 'catalog', title: 'App catalog', page: 'catalog',
    summary: 'One-click installs of popular self-hosted software. Techomato creates the containers, a data folder under /srv/apps, strong passwords and, if you want, a domain with HTTPS.',
    sections: [
      { title: 'What is available', tips: [
        '**Jellyfin** — media server for films, series and music.',
        '**Nextcloud** — files, calendar and contacts (your own Google Drive).',
        '**Gitea** — Git hosting with a web interface (SSH on port 2222).',
        '**Vaultwarden** — password manager compatible with Bitwarden apps.',
        '**Syncthing** — keep folders in sync between devices.',
        '**Home Assistant** — home automation (uses the host network, so no domain).',
        '**n8n** — workflow automation.',
      ] },
      { title: 'Install something', steps: [
        'Open **App catalog** and click the card of the app you want.',
        'Enter a **Name** for this install.',
        'Keep or change the **Port on this server** (1024 or higher). The app is reachable at http://server-ip:port.',
        'Optionally enter a **Domain** and tick **Automatic HTTPS**.',
        'Click **Install**. The dialog then shows the generated login details — **copy them now**, they are shown only once.',
        'Click **Done**. The app is listed under **Installed** with its state: running, stopped, partly running, restarting, unhealthy or containers removed.',
      ] },
      { title: 'Start, stop or delete', tips: [
        '**Stop** keeps the containers; **Start** runs them again, and recreates any that were removed.',
        '**Delete** removes the containers. The files in /srv/apps/<name> are kept.',
        'To update an app or read its logs, open **Containers → Compose**.',
      ] },
    ],
  },
  {
    id: 'databases', title: 'Databases', page: 'databases',
    summary: 'Managed PostgreSQL, MySQL, MariaDB, MongoDB and Redis. Each database runs in its own container with a generated password, backups, users, metrics, optional TLS encryption and read replicas.',
    sections: [
      { title: 'Create a database', steps: [
        'Open **Databases** and click **New database**.',
        'Enter a **Name**, pick the **Engine** and **Version**.',
        'Optionally set a **Memory limit**.',
        'By default only your apps can reach it. Tick **Reachable from this server\'s host** and choose a **Host port** to connect from tools on the server.',
        'Tick **Also from other computers (LAN, VPN and internet)** only if you really need it — use a strong firewall rule with it.',
        'Click **Create**. The card shows the connection string.',
      ] },
      { title: 'Connect your app', steps: [
        'On the database card click the copy icon next to the connection string, or **Copy password**.',
        'Paste it into your app\'s **Environment variables** as DATABASE_URL (or what your framework expects).',
        'Apps reach the database by its container name, so no port needs to be opened.',
      ] },
      { title: 'More actions (⋯ menu)', tips: [
        '**Restart** — restart the database container.',
        '**Backups & restore…** — click **Back up now** for an instant dump, or **Restore** an earlier one. Restoring replaces the current data. The newest 14 dumps of each database are kept here; server backups keep the longer history.',
        '**Logs** — the database server log.',
        '**Health & replication** — connections, size, uptime and replica status.',
        '**Add read replica** / **Remove read replica** — a second copy that follows the main one, for read-heavy apps.',
        '**Add user…** — create an extra user with its own password (and, for SQL engines, its own database). Copy the password from the dialog.',
        '**Switch to version …** — change the engine version on the same data. Back up first; major upgrades may need a dump and restore. PostgreSQL cannot change major version this way: create a new database and move the data with a dump.',
        '**Delete** — removes the container and its data.',
      ] },
      { title: 'Encrypt connections (TLS)', steps: [
        'On the database card click **Turn on** next to TLS and confirm.',
        'The database restarts once with a self-signed certificate.',
        'Click **Copy certificate** and give it to clients that should verify the connection.',
        'New public databases **require** encryption. For an older one, click **Require** next to Encryption: programs connecting without it are then refused, apps on this server included, so update them with the new **From apps** address.',
        'Node.js apps (`pg`, `mysql2`) need the address on the **Node.js** line instead: the connection is encrypted without checking the self-signed certificate. For another computer over IPv6, change the end of its address the same way.',
      ] },
      { title: 'Scheduled backups', text: 'Go to **Automation → New task**, choose **Back up a database**, pick the database and how often.' },
    ],
  },
  {
    id: 'containers', title: 'Containers', page: 'containers',
    summary: 'Full Docker (and Podman) management: containers, images, volumes, networks, Compose projects, private registries, image updates and container backups.',
    sections: [
      { title: 'Choose the engine', text: 'If both Docker and Podman are installed, pick one in **Container engine** at the top. Everything on the page then refers to that engine.' },
      { title: 'Run a container', steps: [
        'On the **Containers** tab click **New container**.',
        'Enter the **Image** (for example nginx:latest) and a **Name**.',
        'Add **Port mappings** as host:container (for example 8080:80).',
        'Add **Environment variables** (KEY=value) and **Volumes** (volume-name:/path/in/container). Only admins can mount host folders.',
        'Choose a **Restart policy** (unless-stopped keeps it running after reboots) and optional **CPU limit** / **Memory limit**.',
        'Click **Create and start**.',
      ] },
      { title: 'Manage containers', tips: [
        'Use **Start**, **Stop** and **Logs** on each row.',
        'The **⋯** menu has **Restart**, **Open terminal** (a shell inside the container), **Update image** (pull the newest image and recreate), **Back up** and **Delete**.',
      ] },
      { title: 'Images, volumes and networks', tips: [
        '**Images** — type a name into **Image to pull** to download it; delete images you no longer use to free disk space.',
        '**Volumes** — persistent data that survives container recreation.',
        '**Networks** — the Docker networks containers are attached to.',
      ] },
      { title: 'Compose projects', steps: [
        'Open the **Compose** tab and click **New project**.',
        'Enter a **Project name** and paste your **compose.yaml**. Optionally add a **.env** file for secrets.',
        'Click **Save & deploy**. The project starts.',
        'Use the **⋯** menu to **Edit**, **Start**, **Restart**, **Stop**, **Pull latest images**, view **Logs** or **Delete**. Only admins can create or change projects, because compose files can reach the host.',
      ] },
      { title: 'Private registries', steps: [
        'Open **Registries**.',
        'Enter the **Registry** (for example ghcr.io), **Username** and **Password or token**.',
        'Click **Sign in**. You can now pull private images in containers, compose projects and apps.',
      ] },
      { title: 'Image updates', text: 'The **Updates** tab checks whether newer images exist for your running containers. Click **Update** to pull and recreate one.' },
      { title: 'Container backups', text: 'Use **⋯ → Back up** on a container to save its filesystem and named volumes. The **Backups** tab lists them; click **Restore** to bring one back. Stop the containers using its volumes first; files created since the backup are not removed.' },
    ],
  },
  {
    id: 'vms', title: 'Virtual machines', page: 'vms',
    summary: 'Run full operating systems (Linux, Windows…) with KVM. Install from an ISO or start in seconds from a cloud image, open the console, take snapshots, clone, pass through a GPU and move VMs between servers.',
    sections: [
      { title: 'Get an installer', steps: [
        'Scroll to **ISO & cloud image library** on the **Virtual machines** page.',
        'Paste a link into **ISO download URL** — an installer .iso, or a cloud image (.img / .qcow2) such as an Ubuntu cloud image.',
        'Click **Download** and wait until it finishes.',
      ] },
      { title: 'Create a VM', steps: [
        'Click **New VM**.',
        'Enter a **Name**, the number of **vCPUs**, **Memory (MB)** and **Disk (GB)**.',
        'Under **Install from** choose **ISO installer** (classic setup) or **Cloud image (cloud-init)** (ready in seconds).',
        'For an ISO pick the **ISO image** and the **Operating system**. For a cloud image pick the **Cloud image** and paste your **SSH public key** so you can log in.',
        'Leave **UEFI firmware** on for modern systems; turn it off for old ones that need legacy BIOS.',
        'Click **Create**. The VM starts.',
      ] },
      { title: 'Use a VM', tips: [
        '**Console** opens the VM screen so you can install the OS or log in.',
        '**Start** and **Shut down** on each row. **Shut down** asks the OS to stop cleanly.',
        'The **⋯** menu: **Restart**, **Force stop** (like pulling the plug), **Snapshots…**, **Clone…**, **Mark as template**, **GPU passthrough…**, **Move to another server**, **Enable autostart** (start with the server) and **Delete**.',
      ] },
      { title: 'Snapshots', steps: [
        'Choose **⋯ → Snapshots…**.',
        'Type a **Snapshot name** and click **Take snapshot** before a risky change.',
        'To go back, click **Revert** on that snapshot. Delete old snapshots to free space.',
      ] },
      { title: 'Templates and clones', text: 'Set up a VM the way you like, then **Mark as template**. Use **Clone…** to create new VMs from it quickly.' },
      { title: 'GPU passthrough', steps: [
        'Shut the VM down.',
        'Choose **⋯ → GPU passthrough…** and click **Attach** next to the GPU.',
        'Start the VM and install the GPU driver inside it. Use **Detach** to give the GPU back to the host.',
      ] },
      { title: 'Move to another server', text: 'Choose **⋯ → Move to another server**, enter the **Destination** server, and tick **Live** to keep the VM running while it moves.' },
    ],
  },
  {
    id: 'storage', title: 'Server storage', page: 'storage',
    summary: 'See every disk and its health, manage LVM volumes and software RAID, and view network interfaces.',
    sections: [
      { title: 'Disks and drives', tips: [
        '**Physical disks** — each disk, its size, model and health (SMART).',
        '**Drives** — mounted file systems and how full they are.',
        '**Software RAID** — status of mdadm arrays, including rebuild progress.',
        '**Network interfaces** — each network card with its address and traffic.',
      ] },
      { title: 'LVM volumes', steps: [
        'Under **LVM volume groups** click **New volume**.',
        'Enter a name and a size (for example 20G).',
        'Use **Resize** to grow a volume, and **Snapshot** to take a point-in-time copy before changes.',
      ] },
    ],
  },
  {
    id: 'shares', title: 'File shares', page: 'shares',
    summary: 'Share folders on this server with Windows, macOS and Linux computers on your network or VPN.',
    sections: [
      { title: 'Share a folder (SMB / NFS)', steps: [
        'Under **File shares** click **New share**.',
        'Enter a **Name** and the **Folder** to share.',
        'Tick **Windows / macOS sharing (SMB)** and list the **Allowed Ubuntu users**, and/or **Linux sharing (NFS)** with the **Allowed clients** (IP addresses or ranges).',
        'Tick **Read only** if people should not change files.',
        'Click **Save**.',
        'SMB users need an SMB password: click **SMB password**, enter the Ubuntu username and set one.',
        'On Windows open \\\\server-ip\\share-name in File Explorer; on macOS use Finder → Go → Connect to Server → smb://server-ip/share-name.',
      ] },
    ],
  },
  {
    id: 's3', title: 'Object storage (S3)', page: 's3',
    summary: 'Run an S3-compatible object store on this server for apps, backups and S3 tools.',
    sections: [
      { title: 'Turn it on and use it', steps: [
        'On the **Object storage** page choose where to **Store data in** and the **Capacity**, then click **Turn on**.',
        'Click **New bucket** and name it.',
        'Click **New access key** on a bucket. Copy the secret now — it is not shown again.',
        'Use the endpoint, key and secret in any S3 tool or SDK. **Quota** limits how big a bucket can get. Only empty buckets can be deleted.',
        '**Restart** or **Stop** the store at the top; **Start** brings it back. If its container was deleted, **Start** recreates it from the saved settings; buckets, files and keys are kept, because they live in the data folder.',
      ] },
    ],
  },
  {
    id: 'files', title: 'Files', page: 'files',
    summary: 'A file manager for the server: browse folders, create, edit, rename and delete files. Admins only.',
    sections: [
      { title: 'Browse and edit', steps: [
        'Open **Files**. Type a path into **Path** and press Enter, or click folders to open them. **Up** goes one level up.',
        'Click a file to open it in the editor. Change it and click **Save**.',
        'Use **New folder** and **New file** to create items in the current folder.',
        'Use the rename and delete icons on each row. Deleting a folder deletes everything in it.',
      ] },
      { title: 'Be careful', text: 'This page works as root. Editing system files (for example in /etc) can break the server. Take a snapshot or backup first.' },
    ],
  },
  {
    id: 'network', title: 'Network: domains, HTTPS and the internet', page: 'network',
    summary: 'Everything needed to make your apps reachable: checking your internet connection over IPv4 and IPv6, opening router ports, the HTTPS reverse proxy, domains and their DNS records (set by hand or automatically in Cloudflare), and Cloudflare Tunnel when ports cannot be opened. The page has two tabs for this: **Internet & HTTPS** and **Domains & DNS**.',
    sections: [
      { title: 'Connectivity check', text: 'Open **Network → Internet & HTTPS**. The **Connectivity** card shows your server\'s local IP, the public IPv4 the internet sees, the server\'s **Public IPv6**, and the router\'s own internet address. Click **Check again** after changes.', tips: [
        '**Router has your public IP** — good: opening ports on this router is enough.',
        '**Two routers** — another router is in front of yours (for example the ISP modem). Forward ports on both, or put the modem in bridge mode.',
        '**CGNAT** — your provider shares one public IPv4 between customers (common with Jio and Airtel), so nothing can reach you over IPv4. If a **Public IPv6** is shown, use IPv6 instead (see **Reach the server over IPv6** below). Otherwise use **Cloudflare Tunnel**, or ask your provider for a public IP.',
      ] },
      { title: 'Reach the server over IPv6 (works behind CGNAT)', steps: [
        'Check that **Connectivity** shows a **Public IPv6** (an address starting with 2…).',
        'IPv6 needs no port forwarding, but routers block incoming IPv6. In the router\'s IPv6 firewall (Jio: **Security → Firewall → IPv6 Firewall Rules → Add new**) add an **Inbound**, **Allow Always** rule with that address as **Destination** for TCP 80 and TCP 443 (and UDP 51820 if you use the VPN). The **Router port forwarding** card lists these ports for you.',
        'In each app\'s settings choose **IPv6** under **Point the domains at this server**. Its DNS record is an **AAAA** record, **Proxied** (orange cloud) in Cloudflare, so visitors who only have IPv4 reach you through Cloudflare.',
        'In Cloudflare set **SSL/TLS** to **Full** once for the whole domain.',
        'If the IPv6 address changes (a new range after a long outage), update the router rules; Automatic DNS updates the records by itself.',
      ] },
      { title: 'Open ports on the router automatically', steps: [
        'On the **Router port forwarding** card switch on **Open ports on the router automatically (UPnP)**.',
        'For a service you run yourself, add its port under **Custom ports** (TCP or UDP) and choose **IPv4, IPv6 or both**. **Router port forwarding** lists what to allow in the router’s IPv6 firewall. **Test from the internet** checks both. Under **IPv6 for containers** (new servers have it on already), turn on IPv6 inside Docker so apps see visitors’ real IPv6 addresses; after updating, run `sudo techomato-setup` once first. With Docker, publish the same number inside and outside (7000:7000). Catalog apps, TCP load balancers, public databases, object storage and containers you create offer the same IPv4 / IPv6 choice; catalog apps open their own ports in the server’s firewall for IPv6. **LiveKit** in the app catalog provides video calls: add custom ports 7881 TCP and 7882 UDP. With **Recording** on, your application starts recordings through LiveKit; give file paths under /out/, and they appear in /srv/apps/<name>/recordings.',
        'Techomato asks the router to forward the ports your apps need (80 and 443 for websites, the VPN port, and so on) and renews this every 20 minutes.',
        'Each port shows a green dot when the router accepted it. If the router refuses, enable UPnP in its admin page, or add the forwards by hand to the server\'s local IP.',
      ] },
      { title: 'Test from the internet', steps: [
        'On the **Test from the internet** card click **Run test**.',
        'Outside servers try to reach each TCP port on your public IPv4 and IPv6 addresses. It takes up to 30 seconds. Behind CGNAT the IPv4 part fails: look at **Over IPv6**. A failing IPv6 port usually means the router’s IPv6 firewall does not allow it yet.',
        'Green means reachable from the internet. If a port fails: check router forwarding, the firewall rules and that the app is running.',
      ] },
      { title: 'HTTPS certificates', steps: [
        'On **Network → Internet & HTTPS**, in **Reverse proxy & HTTPS**, enter your **Let\'s Encrypt email** (used for expiry notices) and click **Save**.',
        'Certificates are requested on the first visit to each domain and renewed by themselves.',
      ] },
      { title: 'Domains and DNS records', text: 'Open **Network → Domains & DNS**. The table lists every domain your apps use:', tips: [
        '**Record to add** — the exact record to create: Type · Name · Value · Cloudflare proxy, for example AAAA · shop · 2405:… · Proxied.',
        '**DNS resolves to** — the addresses the domain points to right now; "(Cloudflare proxy)" when it is behind the orange cloud.',
        '**Points here** — a tick when the domain reaches this server. Behind Cloudflare\'s proxy the addresses are Cloudflare\'s, so the tick needs Automatic DNS to confirm it.',
        'Every domain can point at the same address: the reverse proxy sends each visitor to the right app by the name they typed.',
      ] },
      { title: 'Automatic DNS (Cloudflare)', steps: [
        'On **Network → Domains & DNS**, find **Automatic DNS (Cloudflare)**.',
        'Get a token: open dash.cloudflare.com/profile/api-tokens (the **Copy link** button copies it) → **Create Token** → **Use template** next to **Edit zone DNS** → **Zone Resources**: Include · Specific zone · your domain → **Continue to summary** → **Create Token** → **Copy**.',
        'Paste the token and click **Save**. Techomato checks it with Cloudflare first.',
        'From then on, saving an app creates its record (the type chosen under **Point the domains at this server**), and every 5 minutes Techomato moves the records to the server\'s current IP if it changed. **Update now** does it right away; **Remove** stops the updates and leaves the records as they are.',
        'Techomato only changes records it created or that already point at this server. If a name already points somewhere else, it changes nothing and shows "its A record points to …, which is not this server": delete that record in Cloudflare if the app should take over the name.',
        'A CNAME record (for example from a Cloudflare Tunnel) on the same name is never touched either; it is reported the same way.',
      ] },
      { title: 'Cloudflare Tunnel (no open ports needed)', steps: [
        'In Cloudflare **Zero Trust → Networks → Tunnels → Create a tunnel**, choose **Cloudflared**, name it and copy the token from the install command (the text after --token).',
        'On **Network → Internet & HTTPS**, paste it into **Cloudflare tunnel token** and click **Connect**. The status turns **running**.',
        'In the tunnel\'s **Public hostname** tab, add each domain with **Service type HTTP** and **URL techomato-traefik:80**. Cloudflare creates the DNS record itself, so add no A or AAAA record for it.',
        'In each of those apps\' settings, add the same domain and turn **off** **Automatic HTTPS**: Cloudflare already serves HTTPS, and the app\'s own redirect would make the page loop ("too many redirects").',
        'Visitors reach your apps through Cloudflare even behind CGNAT. The tunnel carries websites only, not the VPN. **Disconnect** removes it.',
      ] },
    ],
  },
  {
    id: 'balancers', title: 'Load balancers', page: 'lb',
    summary: 'Spread traffic over several servers or containers, with health checks, HTTPS, sticky sessions and rate limiting.',
    sections: [
      { title: 'Create a load balancer', steps: [
        'Open **Load balancers** and click **New load balancer**.',
        'Enter a **Name** and choose the **Type**: HTTP (websites, with domains) or TCP (any protocol, on a port).',
        'For HTTP add **Domains**; for TCP set the **Port on this server**.',
        'List the **Backends** — the addresses (ip:port) that should receive traffic.',
        'Optionally turn on **HTTPS with an automatic certificate**, a **Health check path**, **Sticky sessions** and a **Rate limit** with **Burst**.',
        'Click **Save**. Live request counts appear on its card.',
      ] },
    ],
  },
  {
    id: 'firewall', title: 'Firewall', page: 'network',
    summary: 'Control which ports are open on the server. Found under Network → Firewall.',
    sections: [
      { title: 'Turn the firewall on', text: 'Use the switch on the **Firewall** card. Turning it on keeps SSH, HTTP/S, RDP and WireGuard open so you are not locked out. Rules from Anywhere apply to IPv4 and IPv6 alike; a rule limited to an IPv4 range applies to IPv4 only.' },
      { title: 'Add a rule', steps: [
        'Choose the **Action**: allow, deny, reject (refuse with an answer) or limit (allow, but block IPs that connect too often — good for SSH).',
        'Enter the **Port** and **Protocol** (TCP or UDP).',
        'Optionally restrict **From** to an IP or range (for example 192.168.1.0/24), and add a **Note** to remember why.',
        'Click **Add rule**. Delete rules with the trash icon.',
      ] },
    ],
  },
  {
    id: 'vpn', title: 'VPN (WireGuard)', page: 'network',
    summary: 'Reach the server and its private services safely from anywhere, as if you were at home. Found under Network → VPN.',
    sections: [
      { title: 'Set up the VPN', steps: [
        'Open **Network → VPN**.',
        'Check **Public address of this server** — your public IP or a domain that points to it. **Use IPv4** and **Use IPv6** fill in the server\'s addresses; behind CGNAT choose **Use IPv6**. Click **Set up VPN**.',
        'Over IPv4, forward UDP 51820 on the router to the server (see **Router port forwarding** on the Internet & HTTPS tab).',
        'Over IPv6, add an **Inbound**, **Allow Always** rule for UDP 51820 to the server\'s IPv6 address in the router\'s IPv6 firewall. The phone or laptop must have IPv6 too: mobile data and phone hotspots usually do; some office or hotel Wi-Fi does not.',
        'Changing the address only affects devices added afterwards. If the server\'s address changes, remove and re-add your devices.',
      ] },
      { title: 'Add a phone or laptop', steps: [
        'Type a device name into **Add a device** and click **Add**.',
        'The **Device configuration** dialog appears. Install the WireGuard app on the device. On a phone or tablet tap **+** in that app and scan the QR code; on a computer click **Copy** and import the text.',
        'Turn the tunnel on in the WireGuard app. The **VPN devices** list shows the **Last handshake** and **Traffic** once it connects.',
        'Over the VPN the server is at 10.88.0.1. Remove a lost device with its remove icon — it can no longer connect.',
      ] },
    ],
  },
  {
    id: 'rdp', title: 'Remote desktop', page: 'network',
    summary: 'Use the Ubuntu server\'s graphical desktop from Windows Remote Desktop or any RDP app. Found under Network → Remote desktop.',
    sections: [
      { title: 'Turn it on', steps: [
        'Open **Network → Remote desktop**.',
        'Enter an **RDP username** and **RDP password** and click **Enable**.',
        'On Windows open Remote Desktop Connection, type the server address (use the VPN address 10.88.0.1 from outside your home) and sign in.',
        'Use **Update credentials** to change the password, or **Disable** to turn it off.',
        'Enabling opens port 3389 in the firewall (unless you already have a rule for it); disabling closes it.',
      ] },
    ],
  },
  {
    id: 'backups', title: 'Backups', page: 'backups',
    summary: 'Encrypted, deduplicated backups of the server with restic — to a local disk, another server or cloud storage (S3, Backblaze B2, SFTP). Old backups are pruned by the rules you set.',
    sections: [
      { title: 'Set up backups', steps: [
        'Open **Backups** and scroll to **Settings**.',
        '**Repository** — where backups go: a local path (/mnt/backup/techomato), or s3:…, b2:…, sftp:user@host:/path, rest:https://….',
        '**Encryption password** — keep a copy somewhere safe. Without it the backups cannot be restored.',
        '**What to back up** — one path per line (for example /srv and /var/lib/techomato).',
        '**Exclude** — patterns to skip, one per line (for example *.tmp).',
        '**Storage credentials** — for cloud destinations, for example AWS_ACCESS_KEY_ID=… and AWS_SECRET_ACCESS_KEY=….',
        'Set how many backups to keep: **Keep daily**, **Keep weekly**, **Keep monthly**.',
        'Click **Save**, then **Back up now** for the first backup.',
      ] },
      { title: 'Run backups on a schedule', text: 'Go to **Automation → New task**, choose **Back up the server (Restic)** and how often (for example every day).' },
      { title: 'Check and restore', steps: [
        'Click **Verify** now and then — it checks that the backup data is complete and readable.',
        'In **Snapshots**, click **Restore** on the backup you want.',
        'Files are restored into a separate folder; existing files are not touched. Copy back what you need. Only databases from the **Databases** page are dumped first: stop virtual machines and other containers before a backup you must rely on.',
      ] },
    ],
  },
  {
    id: 'automation', title: 'Automation', page: 'automation',
    summary: 'Scheduled tasks and alerts: backups, redeploys, restarts, VM start/stop, updates, uptime checks and warnings when CPU, memory or disk get too high — with webhook and email notifications.',
    sections: [
      { title: 'Create a task', steps: [
        'Open **Automation** and click **New task**.',
        'Choose **What** to do (see the list below) and give it a **Name**.',
        'Pick the target (database, app, VM or container) when the task needs one.',
        'Choose how often it runs, from every minute to every week.',
        'For alerts set the **Threshold (%)**; for uptime checks the **URL**.',
        'Optionally add a **Webhook** (called with JSON on alerts and failures — works with Slack, Discord and others) and tick **Also email alerts and failures**, then keep the default recipients or enter addresses for this task.',
        'Keep **Enabled** on and click **Save**.',
      ] },
      { title: 'Task types', tips: [
        '**Back up the server (Restic)**, **Back up a database**.',
        '**Redeploy an app**, **Restart an app**, **Restart a container**.',
        '**Start a VM**, **Shut down a VM** — for example to run a VM only during work hours.',
        '**Alert when CPU is high**, **Alert when memory is high**, **Alert when disk is nearly full**.',
        '**Uptime check (website or API)** — alerts when the URL stops answering.',
        '**Install Ubuntu updates (apt upgrade)**, **Update Techomato Cloud**.',
      ] },
      { title: 'Manage tasks', text: 'Each task shows when it last ran and the result. Use **Run now** to test it, **Edit** to change it and **Delete** to remove it. Email needs to be set up under **System → Email alerts**. An alert emails only when it fires: a CPU, memory or disk alert when the value reaches the threshold (repeated every hour while it stays there), an uptime check when the site goes down or comes back, other tasks when they fail, never when they succeed. **Run now** alerts at once if the threshold is reached or the site is down, and so does the next check after you edit the task. If an email cannot be sent, the bell (top right) says why. An alert email says what failed and why, with the app or container state and its last log lines (for CPU, memory and disk alerts, the biggest users). Passwords and secret variables Techomato knows are masked; anything else your app prints is sent as it is, so choose recipients with that in mind.' },
    ],
  },
  {
    id: 'services', title: 'Services', page: 'services',
    summary: 'The background services (systemd units) running on Ubuntu — Docker, SSH, the web proxy and everything else.',
    sections: [
      { title: 'Manage a service', steps: [
        'Open **Services**. Type into **Find a service** to filter; **Running only** hides stopped ones.',
        'Use **Start** and **Stop** on a row.',
        'The **⋯** menu has **Restart**, **Reload configuration**, **Start at boot** and **Don\'t start at boot**.',
      ] },
      { title: 'Be careful', text: 'Stopping docker, ssh or techomato-core can make apps or this app unreachable.' },
    ],
  },
  {
    id: 'logs', title: 'Logs', page: 'logs',
    summary: 'The system journal: messages from every service on the server, searchable and live.',
    sections: [
      { title: 'Find a problem', steps: [
        'Open **Logs**.',
        'Optionally type a **Service** name (for example docker.service) to see only that service.',
        'Type words into **Search messages** to filter.',
        'The list starts at **Warning and above**. Set **Minimum level** to **Error and above** for failures only, or **Info and above** for everything.',
        'With **Live** on, new lines appear by themselves. Turn it off to read without the list moving. Errors are red, warnings orange.',
      ] },
      { title: 'App logs', text: 'Logs of your apps are on each app\'s page (**Runtime logs** and **Errors**); container and database logs are in their own menus.' },
    ],
  },
  {
    id: 'security', title: 'Security', page: 'security',
    summary: 'Blocked brute-force attempts, SSH settings, pending Ubuntu security updates and a vulnerability scan for container images.',
    sections: [
      { title: 'Ubuntu updates', text: 'The **Operating system updates** card shows pending and security updates and whether a reboot is required. Schedule them with **Automation → Install Ubuntu updates**.' },
      { title: 'What the page shows', tips: [
        '**Brute-force protection** — IP addresses blocked after too many failed logins. Click **Unban** if you blocked yourself.',
        '**SSH** — your SSH settings, with advice. Best practice: use SSH keys and set PasswordAuthentication no.',
        '**Vulnerability scan** — enter an **Image to scan** (for example nginx:latest) and run the scan. It lists packages with known high or critical vulnerabilities and the version that fixes them.',
      ] },
    ],
  },
  {
    id: 'system', title: 'System', page: 'system',
    summary: 'Keep Techomato Cloud up to date, repair or roll back an installation, and set up email for alerts.',
    sections: [
      { title: 'Update Techomato Cloud', steps: [
        'Open **System → Updates & repair**.',
        'The **Techomato Cloud** card shows the installed version and whether an update exists. The server checks once an hour; click **Check for updates** to ask right away.',
        'When a new version is available, click **Install update**. A normal sudo apt upgrade, or the **Install Ubuntu updates** task, updates Techomato too.',
        'After an update, close the app and open it again so the window loads the new version too.',
        'The server setup then runs by itself: it adds missing tools and firewall protection, without upgrading packages you already have. Its log is under **Last server setup log**.',
        'If something goes wrong, click **Repair** to reinstall the current version without touching your data.',
        'To go back to an earlier version, choose it in **Release to roll back to** and click **Roll back**.',
      ] },
      { title: 'Email for alerts', steps: [
        'Open **System → Email alerts**.',
        'Enter the **SMTP server** (smtp://host:587 or smtps://host:465), **Username**, **Password**, **From address** and **Default recipients**.',
        'Each app (its settings, **Email me when a deploy fails**) and each Automation task can use the default recipients or its own addresses.',
        'Most providers need an SMTP key or app password, not your account password. **Brevo**: smtp://smtp-relay.brevo.com:587, Username = the **Login** under Brevo → Settings → SMTP & API → SMTP, Password = an **SMTP key** (starts with xsmtpsib-, not an API key xkeysib-). **Gmail**: smtps://smtp.gmail.com:465 with an app password (Google Account → Security → App passwords).',
        'The **From address** must be a sender your provider has verified (for Brevo: Senders, Domains & Dedicated IPs).',
        'Click **Save**, then **Send test email** to check it arrives.',
        'To be told about successes too, switch on **Email me about everything** and **Save**. You then get an email for every change made in the app (start, restart, stop, create, delete — apps, containers, databases, catalog apps, virtual machines and the rest), every deploy, every backup and every task run, including tasks without their own email tick (such a task emails a repeated failure only the first time, until it succeeds again). CPU, memory, disk and uptime checks still email only when something is wrong. You also get an email when a Docker container crashes or restarts by itself: at most one an hour per container, and not for containers you stop. A crash while Techomato Core is not running is missed. App cron jobs and commands typed in a terminal are not emailed.',
        'Test says **curl: (67) Login denied**: the provider refused the username or password. Make a new SMTP key, copy the Login exactly, and check the provider has SMTP turned on for your account (Brevo approves new accounts first).',
        'To receive mail at your domain (alerts@yourdomain), use your DNS provider\'s forwarding, for example **Cloudflare → Email → Email Routing**. The server itself cannot receive mail behind CGNAT.',
      ] },
    ],
  },
  {
    id: 'settings', title: 'Settings, users and security', page: 'settings',
    summary: 'Theme, who can use the server and with which role, two-step verification, API keys for scripts and remote access, and the audit log of every change.',
    sections: [
      { title: 'Theme', text: 'Under **App theme** choose **Light**, **Dark** or **System** (follow Windows).' },
      { title: 'Add a user', steps: [
        'Open **Settings → Users & access**.',
        'The person needs an Ubuntu account on the server in the techomato group. On the server run: sudo usermod -aG techomato their-username. They log out and back in once.',
        'Enter the person\'s **Ubuntu username**, choose a **Role** and click **Add**.',
        'Remove a user to make them a viewer again. **Reset 2FA** helps someone who lost their phone.',
      ] },
      { title: 'Give a whole Ubuntu group a role', text: 'Under **Group roles** enter the **Ubuntu group** and a **Group role**, then click **Add**. Members get the higher of their own role and the group role.' },
      { title: 'Two-step verification (MFA)', steps: [
        'Under **Two-step verification** click **Set up**.',
        'Add a new account in an authenticator app (Microsoft Authenticator, Google Authenticator…) and type the secret key shown in the dialog.',
        'Enter the 6-digit **Verification code** and click **Turn on**.',
        'From now on, changes ask for a code once every 15 minutes. After 5 wrong codes you must wait 5 minutes.',
        'To turn it off, click **Turn off** and enter a current code.',
      ] },
      { title: 'API keys and remote access', steps: [
        'Under **API keys** enter a **Key name**, choose a **Key role** and click **Create key**.',
        'Copy the key now — it is not shown again. Send it as the header Authorization: Bearer tc_….',
        'Switch on **Remote API** to allow access over the VPN at 10.88.0.1:7878 (only with a key).',
        'Revoke a key with its icon; anything using it stops working immediately.',
      ] },
      { title: 'History', tips: [
        '**Sign-in history** — who connected, when, from where and with which role.',
        '**Audit log** — every change: who did what and whether it worked.',
      ] },
    ],
  },
  {
    id: 'help', title: 'Troubleshooting',
    summary: 'Quick answers to the most common problems.',
    sections: [
      { title: 'The app says "Core offline"', steps: [
        'Make sure the server is on and reachable.',
        'On the server run: sudo systemctl status techomato-core. Start it with sudo systemctl start techomato-core.',
        'If it keeps failing, run sudo techomato-setup to repair the installation, or use **System → Repair** once it is back. sudo journalctl -u techomato-core shows why it stopped.',
      ] },
      { title: 'My domain does not open', steps: [
        'In **Network → Domains & DNS**, check **Points here** for the domain. If not, fix the A or AAAA record at your DNS provider (or read the Automatic DNS message under it) and wait a few minutes.',
        'Run **Test from the internet**. If ports 80/443 fail, set up router port forwarding; behind CGNAT use IPv6 with the router\'s IPv6 firewall rules, or a Cloudflare Tunnel.',
        'Cloudflare error 521 or 522: Cloudflare cannot reach the server. Check the router\'s IPv6 firewall rules and that the AAAA record has the server\'s current IPv6.',
        '"Too many redirects": with a Cloudflare Tunnel, turn off the app\'s **Automatic HTTPS**; with an AAAA or A record behind the orange cloud, set Cloudflare **SSL/TLS** to **Full**.',
        'Check the app is running and its **Runtime logs** show no errors.',
      ] },
      { title: 'After a power cut', steps: [
        'Core, Docker, apps, databases, the web proxy, object storage, the tunnel, the VPN, remote desktop, the firewall and file shares all start again by themselves once the server has booted. Apps you stopped on purpose stay stopped.',
        'Virtual machines start only if **Autostart** is on for them (Virtual machines page); it is off by default.',
        'A deploy cut off by the power loss is marked failed and the previous version keeps running: click **Deploy** again.',
        'For the server to boot by itself when power returns, set **Restore on AC Power Loss** (or "After Power Failure") to **Power On** in the computer\'s BIOS/UEFI. A small UPS for the server and router avoids the cut altogether.',
        'If the router got a new IPv6 range, update its IPv6 firewall rules; Automatic DNS moves the DNS records within 5 minutes.',
      ] },
      { title: 'A deploy failed', steps: [
        'Open the app, go to **Deploys** and open the failed deploy\'s log. The last lines usually say what went wrong.',
        'Common causes: wrong **Build command** or **Start command**, the app listening on a different **Port**, or a missing environment variable.',
        'Your previous version keeps running. Fix the setting and click **Deploy** again, or roll back.',
      ] },
      { title: 'My app shows "Bad Gateway"', steps: [
        'Nothing answers on the app\'s **Port** inside its container. New deploys check this and say why in the deploy log; the previous version keeps running.',
        'Set **Port** to the port your app prints when it starts, or make the app use the PORT variable.',
        'The app must listen on 0.0.0.0, not on localhost. Addresses like localhost:5173 in the app\'s log are inside its container; open the app through its domain or name.localhost instead.',
        'A React or Vite frontend should use the **Static site** type (Build command npm run build, Output folder dist), not a dev server.',
      ] },
      { title: '"Not allowed" messages', text: 'Your role does not allow that action. Ask an admin to change your role in **Settings → Users & access**.' },
      { title: '"Enter your authenticator code"', text: 'Two-step verification is on. Enter the current 6-digit code from your authenticator app. Codes change every 30 seconds — check the phone\'s clock if codes keep failing.' },
      { title: 'Disk is full', steps: [
        'In **Containers → Images** delete images you no longer use.',
        'Delete old VM snapshots and unused ISOs.',
        'Check backup folders and old database backups. **Server storage** shows which drive is full.',
      ] },
    ],
  },
]
