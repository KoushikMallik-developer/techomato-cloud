# Catalog: n8n (automation)

Build automations by connecting services in a visual editor.

## Install

![Catalog: n8n (automation): Install](../images/guide/catalog-n8n.webp)

1. Click **Install** on the **n8n** card.
2. Keep port **5678** or change it. Add a **Domain** if other services must call your workflows (webhooks).
3. Click **Install**, then open the address.

## First setup

1. Create the owner account on the first visit, immediately.
2. Open **Credentials** under **Installed** here in Techomato and keep a copy of `N8N_ENCRYPTION_KEY`: it protects the logins you save inside n8n.
3. Create a workflow, add a trigger (schedule or webhook) and the steps after it, test it, then activate it.

## Good to know

- All data is in `/srv/apps/n8n`.
- Webhook addresses use the domain (or server address) set at install time; change it through **Settings**.
- A public webhook needs the domain reachable from the internet. A **VPN only** n8n cannot receive calls from outside services.

---

[All topics](README.md) · Previous: [Catalog: Home Assistant (smart home)](catalog-homeassistant.md) · Next: [Catalog: LiveKit (video calls)](catalog-livekit.md)
