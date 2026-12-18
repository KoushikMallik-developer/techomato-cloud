# Getting started

Techomato Cloud turns an Ubuntu 24.04 computer into your own private cloud. From this app you host websites and APIs, run databases, containers and virtual machines, and manage disks, domains, the firewall, the VPN and backups — all on your own hardware.

## How it fits together

Two parts work together. **Techomato Core** is a background service on the server that does the actual work (it runs Docker, libvirt, Traefik, restic and so on). **Techomato Cloud Desktop** — this app — is the control panel. Every button you press here sends a request to Core.

## Install on the server

1. Install Ubuntu 24.04 LTS with a desktop on the computer you want to use as your server: Ubuntu Desktop, or Ubuntu Server plus `sudo apt install ubuntu-desktop`. This app runs on that desktop.
2. On the server run: `curl -fsSL https://koushikmallik-developer.github.io/techomato-cloud/install.sh | sudo bash`. It adds the Techomato package source, installs Core and the desktop app, then runs `techomato-setup`, which installs Docker, Podman, KVM, the reverse proxy and the other tools.
3. Log out and back in once, then open **Techomato Cloud** from the app grid. Run `sudo techomato-setup` again at any time to repair the installation.
4. The app connects to Core by itself. The text under the logo shows the Core version and **online** in green when it is connected.

## The window

![Getting started: The window](../images/guide/home.webp)

- **Menu** on the left — every area of the app. The page you are on is marked with a coloured bar.
- **Search** at the top — opens the command palette.
- **Bell** at the top right — recent alerts. The number shows how many are unread. New alerts also appear as Ubuntu desktop notifications.
- **Terminal** and **Help** sit near the bottom of the menu. The last item, **System**, has the tabs **Updates & repair**, **Email alerts**, **Security** and **Settings**.
- In a narrow window the menu shrinks to icons. Hover or tab to an icon to see its name.
- On a phone the menu slides in from the left: tap the button at the top left, and tap outside it to close it.
- If Core stops answering, **Offline · showing saved data** appears at the top: pages show what they loaded last, and changes are not possible until Core is back.

## Find anything with Ctrl+K

![Getting started: Find anything with Ctrl+K](../images/guide/search.webp)

1. Press **Ctrl+K** (or **Ctrl+P**), or click the search box at the top.
2. Type a page name or what you want to do, for example "firewall" or "postgres". Names of your apps, databases, containers, virtual machines and load balancers are found too: choosing one opens it, or scrolls to it and marks it.
3. Choose with the arrow keys and press **Enter**.
4. **Alt+←** and **Alt+→** go back and forward between pages.

## Your first hour: a recommended order

1. Open **System** and check you run the latest version.
2. Open **Network → Internet & HTTPS** and read the **Connectivity** card: it tells you how the internet can reach your server. Save your **Let's Encrypt email** there.
3. Open **System → Settings** and turn on **Two-step verification**.
4. Open **Backups**, choose where backups go, and run the first one.
5. Open **Automation** and add a daily backup task and a disk-space alert. Set up **System → Email alerts** so they reach you.
6. Now host something: **Apps** for your own code, **App catalog** for ready-made services.

## Who can do what (roles)

Every person signs in with their Ubuntu account. Their role decides what they can do.

- **Admin** — full control, including users, firewall, files, backups, system updates and settings.
- **Operator** — can deploy and manage apps, databases, containers and VMs, but cannot change system-level settings, run update or backup tasks, or build apps from files on this server.
- **Viewer** — read-only. Passwords and secrets are hidden, including catalog **Credentials**.
- Your name and role show in the top-left corner under **Core … · online**. On a page your role can only look at, a note says so and the buttons that change things are greyed out.
- Only members of the `techomato` Linux group can connect at all. The installer adds the user who installed it. With no users configured, every member of that group is an admin; add users under **System → Settings → Users & access** to give them other roles.

## Messages and confirmations

- Green messages at the bottom of the window confirm that an action worked.
- Red bars show an error with the reason. Many have a **Retry** button.
- Actions that delete or overwrite something, or stop a database, container, service or catalog service, ask you to confirm first.
- With two-step verification on, a change asks for your 6-digit code once every 15 minutes.

---

[All topics](README.md) · Next: [Home](home.md)
