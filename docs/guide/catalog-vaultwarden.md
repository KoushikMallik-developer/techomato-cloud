# Catalog: Vaultwarden (passwords)

A password manager server that works with the official Bitwarden browser extensions and phone apps.

## Before you install

Browsers only allow the web vault over **HTTPS**, so Vaultwarden needs a domain with **Automatic HTTPS** (or use it as `http://localhost:8222` on the server itself). Point the domain here first.

## Install

![Catalog: Vaultwarden (passwords): Install](../images/guide/catalog-vaultwarden.webp)

1. Click **Install** on the **Vaultwarden** card.
2. Enter a **Domain** and keep **Automatic HTTPS** on.
3. Click **Install** and keep the **Admin token** safe.
4. Open `https://your-domain`.

## First setup

1. Click create account and choose a strong master password. It cannot be recovered.
2. **Close registration** once your accounts exist, or strangers can sign up: **Containers → Compose → ⋯ → Edit**, change `SIGNUPS_ALLOWED=true` to `SIGNUPS_ALLOWED=false`, **Save & deploy**.
3. In the Bitwarden app or extension choose a self-hosted server, enter your `https://` address and sign in.
4. The admin page is at `/admin`; sign in with the Admin token from **Credentials**.

## Good to know

- All data is in `/srv/apps/vaultwarden`. Back it up regularly and keep a copy of the backup password somewhere other than this vault.
- **VPN only** keeps the vault off the internet. It needs a domain and **HTTPS over the VPN** (a Cloudflare token, see **Apps → HTTPS over the VPN**); give the domain an **A record** to 10.88.0.1, **DNS only**, and keep the VPN on to sync.

---

[All topics](README.md) · Previous: [Catalog: Gitea (Git hosting)](catalog-gitea.md) · Next: [Catalog: Syncthing (file sync)](catalog-syncthing.md)
