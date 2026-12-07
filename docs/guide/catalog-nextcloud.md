# Catalog: Nextcloud (files and calendar)

Your own cloud drive with calendar and contacts. Techomato installs Nextcloud together with its MariaDB database and Redis cache.

## Install

![Catalog: Nextcloud (files and calendar): Install](../images/guide/catalog-nextcloud.webp)

1. Click **Install** on the **Nextcloud** card.
2. Keep port **8090** or change it. Adding a **Domain** now is recommended: Nextcloud only answers on addresses it knows.
3. Click **Install** and note the **Admin user** (`admin`) and **Admin password** (also under **Credentials** later).
4. Wait a minute or two for the first start, then open the address.

## First setup

1. Sign in as `admin` with the password from the dialog.
2. Create a user for each person under **Users** (top-right menu) instead of sharing the admin account.
3. Install the Nextcloud app on computers and phones, enter your server address and sign in.
4. Calendar and Contacts are added from **Apps** in the top-right menu.

## Good to know

- Files are in `/srv/apps/nextcloud/html/data`, the database in `/srv/apps/nextcloud/db`.
- **Untrusted domain** message: the address you typed is not in Nextcloud's list. Use the address from the install dialog, change the domain through **Settings** under **Installed**, or add it to `trusted_domains` in `/srv/apps/nextcloud/html/config/config.php`.
- Without a domain, a changed IPv6 address is refused as untrusted: use a domain for lasting IPv6 access.
- Back up with the service stopped so files and database match.
- To run a maintenance command: `sudo docker compose -p nextcloud -f /var/lib/techomato/compose/nextcloud/compose.yaml exec -u www-data nextcloud php occ status`.

---

[All topics](README.md) · Previous: [Catalog: Jellyfin (media)](catalog-jellyfin.md) · Next: [Catalog: Gitea (Git hosting)](catalog-gitea.md)
