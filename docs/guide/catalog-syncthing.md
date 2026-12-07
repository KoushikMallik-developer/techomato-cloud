# Catalog: Syncthing (file sync)

Keeps folders identical on this server, laptops and phones, directly between your devices.

## Install

![Catalog: Syncthing (file sync): Install](../images/guide/catalog-syncthing.webp)

1. Click **Install** on the **Syncthing** card.
2. Keep port **8384** for the web page. Ports **22000** (sync) and **21027** (discovery) are published too.
3. Click **Install**, then open the address.

## First setup

1. **Set a password immediately**: **Actions → Settings → GUI**, enter a GUI user and password and save. Until then anyone who can reach the page controls it.
2. Install Syncthing on your laptop or phone.
3. On the server page choose **Actions → Show ID** and copy the ID.
4. On the other device add a remote device with that ID, then accept the request on the server page.
5. Add a folder on one side and share it with the other. On the server, use paths under `/var/syncthing`.

## Good to know

- The server stores everything in `/srv/apps/syncthing`.
- Sync is not a backup: a deleted file is deleted everywhere. Keep **Backups** on.
- From outside your home, devices connect better when port 22000 is reachable. With **VPN only**, they sync only while connected to the VPN.

---

[All topics](README.md) · Previous: [Catalog: Vaultwarden (passwords)](catalog-vaultwarden.md) · Next: [Catalog: Home Assistant (smart home)](catalog-homeassistant.md)
