# App catalog

One-click installs of popular self-hosted software. Techomato creates the containers, a data folder under /srv/apps, strong passwords and, if you want, a domain with HTTPS. Each service has its own topic below.

## What is available

![App catalog: What is available](../images/guide/catalog.webp)

- **Jellyfin** — films, series and music on any device. Port 8096.
- **Nextcloud** — files, calendar and contacts (your own Google Drive). Port 8090.
- **Gitea** — Git hosting with a web interface. Port 3000, SSH on 2222.
- **Vaultwarden** — password manager for the Bitwarden apps. Port 8222.
- **Syncthing** — keep folders in sync between devices. Port 8384.
- **Home Assistant** — home automation. Port 8123.
- **n8n** — workflow automation. Port 5678.
- **LiveKit** — video calls and screen sharing for your own applications. Port 7880.

## Install a service

1. Open **App catalog** and click **Install** on its card (**Install another** adds a second copy).
2. Enter a **Name** (lowercase letters, digits and dashes). It names the containers and the data folder `/srv/apps/<name>`.
3. Keep or change the **Port on this server** (1024 or higher, not 8082). The service opens at `http://server-ip:port`.
4. Optionally enter a **Domain**. Then choose **Automatic HTTPS** and, under **Point the domains at this server**, how the DNS record is made.
5. Under **Reachable over** choose **IPv4 and IPv6**, **IPv4 only** or **IPv6 only**.
6. Or tick **VPN only** (see "VPN only services").
7. Click **Install**. The dialog shows the address, data folder, login details and next steps. Wait a minute or two: the image downloads first.
8. Click **Done**, then open the address in a browser and finish the setup right away — on several services the first visitor can claim the administrator account.

## The Installed list

- Each row shows the name, address, reach (or VPN only) and state: running, stopped, partly running, restarting, unhealthy or containers removed.
- **Credentials** — passwords, tokens and keys (only for services that have some). **Settings** — port, domain and access. **Start** and **Stop**, and **⋯** with **Logs**, **Update to the latest version** and **Delete**.

## See the passwords again

![App catalog: See the passwords again](../images/guide/catalog-credentials.webp)

1. Under **Installed** click **Credentials**.
2. Click **Show** to reveal the values, or the copy icon to copy one without showing it.
3. These are the values the service was installed with. A password you later changed inside the service is not shown. Viewers cannot see them.

## Change settings after installing

![App catalog: Change settings after installing](../images/guide/catalog-settings.webp)

1. Under **Installed** click **Settings** (not offered for Home Assistant).
2. Change the **Port on this server**, **Domain**, **VPN only** (with its HTTPS and DNS switches), **Automatic HTTPS**, the DNS record or **Reachable over**. For LiveKit recordings, also how long they are kept and whether they are backed up.
3. Click **Save**. The service restarts if its address changed; data and passwords stay. A stopped service stays stopped.
4. If you removed or changed a domain, delete its old DNS record yourself.

## Start, stop, update, delete

- **Stop** keeps the containers; **Start** runs them again, and recreates any that were removed.
- **Update**: **⋯ → Update to the latest version** downloads the newest images and restarts the service. Back up first.
- **Logs**: **⋯ → Logs**.
- **Environment variables, versions and volumes**: **Containers → Compose → ⋯ → Edit**, then **Save & deploy** (admins). If you change the published ports or labels there, **Settings** will no longer rewrite them.
- **Delete** removes the containers; the files in `/srv/apps/<name>` are kept. Installing again with the same name creates new passwords, which a service with its own database (such as Nextcloud) will not accept for its old data.

## Back up your catalog data

All data is under `/srv/apps`, which the default backup includes. Databases inside catalog services are copied while running, so their copy may not restore cleanly: for a backup you must rely on, **Stop** the service, run **Backups → Back up now**, then **Start** it.

## VPN only services

**VPN only** publishes a service on the VPN address alone, and its domain refuses everyone else.

1. Set up the VPN under **Network → VPN** and add each device.
2. Tick **VPN only** while installing, or later in the service's **Settings**.
3. Without a domain, open `http://10.88.0.1:port`. With a domain, give it an **A record** to 10.88.0.1, **DNS only** (made for you when automatic DNS is on), and open http://, or turn on **HTTPS over the VPN** for https:// (see **Apps → HTTPS over the VPN**).
4. Switch the VPN off and check that it no longer opens.

- Not offered for **Home Assistant** and **LiveKit** (they use the host network).
- **Vaultwarden** works only over HTTPS, so its **VPN only** needs a domain and **HTTPS over the VPN**.
- Apps that remember their own address (Nextcloud's trusted domains, for example) may need the new one added.
- After removing **VPN only** from something with a domain, its DNS record may still point to 10.88.0.1.
- Compose projects you wrote yourself have no switch: publish their ports on 10.88.0.1, for example `10.88.0.1:8080:80`.

---

[All topics](README.md) · Previous: [Apps](apps.md) · Next: [Catalog: Jellyfin (media)](catalog-jellyfin.md)
