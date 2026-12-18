# Catalog: LiveKit (video calls)

A video, audio and screen-sharing server for applications you build. It has no web page of its own: your application connects to it with an API key and secret.

## Install

![Catalog: LiveKit (video calls): Install](../images/guide/catalog-livekit.webp)

1. Click **Install** on the **LiveKit** card.
2. Enter a **Domain** (recommended: browsers need a secure connection for camera and microphone) and keep **Automatic HTTPS** on.
3. Choose **Reachable over**. Behind CGNAT only IPv6 reaches you from the internet.
4. Optionally switch on **Recording** (see below).
5. Click **Install** and copy the **API key** (`techomato`) and **API secret**.

## Open the media ports

1. Under **Network → Internet & HTTPS → Custom ports** add **7881 TCP** and **7882 UDP**. Without a domain add **7880 TCP** too.
2. For IPv6 from the internet, allow the same ports in the router's IPv6 firewall. For IPv4, forward them on the router.

## Connect your application

1. Server address: `wss://your-domain`, or `ws://server-ip:7880` without a domain.
2. Give your application's **backend** the API key and secret and let it create access tokens with a LiveKit server SDK. Never put the secret in a web page or phone app.
3. In an **Apps** app, put them in **Environment variables and secrets**.

## Recording

1. Switching on **Recording** at install adds LiveKit Egress and Redis. Plan for 4 more CPU cores and 4 GB more memory. It cannot be added later; install again to get it.
2. Choose **Delete recordings after (days)** (0 keeps them) and whether to **Include recordings in backups**. Both can be changed in **Settings**.
3. Your application starts a recording through LiveKit and gives a file path under `/out/`. The files appear in `/srv/apps/livekit/recordings`, which only an administrator can open.
4. Record people only with their consent.

---

[All topics](README.md) · Previous: [Catalog: n8n (automation)](catalog-n8n.md) · Next: [Databases](databases.md)
