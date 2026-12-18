# Catalog: Home Assistant (smart home)

Controls and automates smart-home devices. It uses the server's own network so it can discover devices.

## Install

![Catalog: Home Assistant (smart home): Install](../images/guide/catalog-homeassistant.webp)

1. Click **Install** on the **Home Assistant** card.
2. Keep or change the **Name** and click **Install**. The port is always **8123** and domains are not supported.
3. If the server's firewall is on, open **Network → Internet & HTTPS → Custom ports** and add **8123 TCP**.
4. Open `http://server-ip:8123` from a computer on your home network.

## First setup

1. Create the owner account, name your home and set its location and time zone.
2. Add the devices Home Assistant found, or add more under **Settings → Devices & services**.
3. Install the Home Assistant app on your phone and enter the same address. Away from home, connect the VPN first and use `http://10.88.0.1:8123`.

## Good to know

- Configuration is in `/srv/apps/homeassistant`.
- The container's time zone is UTC. Change `TZ=UTC` in **Containers → Compose → ⋯ → Edit** if logs should show local time.
- USB sticks (Zigbee, Z-Wave) are not passed through; add a `devices:` entry in the Compose file.
- There is no **Settings** button and no **VPN only** switch for this service. Control who reaches port 8123 with the firewall.

---

[All topics](README.md) · Previous: [Catalog: Syncthing (file sync)](catalog-syncthing.md) · Next: [Catalog: n8n (automation)](catalog-n8n.md)
