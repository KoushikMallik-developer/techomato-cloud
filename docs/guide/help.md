# Troubleshooting

Quick answers to the most common problems.

## The app says "Core offline"

1. Make sure the server is on.
2. Run `sudo systemctl status techomato-core`, and start it with `sudo systemctl start techomato-core`.
3. If it keeps failing, run `sudo techomato-setup`. `sudo journalctl -u techomato-core` shows why it stopped.
4. "Cannot reach Techomato Core" for a new user: add them to the techomato group, then they log out and in again.

## My domain does not open

1. In **Network → Domains & DNS** check **Points here**. If not, fix the record (or read the Automatic DNS message) and wait a few minutes.
2. Run **Test from the internet**. If 80/443 fail, forward the ports; behind CGNAT use IPv6 or a Cloudflare Tunnel.
3. Cloudflare error 521 or 522: check the router's IPv6 firewall rules and that the AAAA record has the current IPv6.
4. "Too many redirects": with a Tunnel turn off **Automatic HTTPS**; behind the orange cloud set Cloudflare **SSL/TLS** to **Full**.
5. Check the app is running and its **Runtime logs** show no errors.

## A deploy failed

1. Open the app, go to **Deploys** and read the failed deploy's log from the bottom.
2. Common causes: wrong build or start command, a different **Port**, a missing environment variable.
3. The previous version keeps running. Fix and **Deploy** again, or roll back.

## My app shows "Bad Gateway"

1. Nothing answers on the app's **Port** inside its container.
2. Set **Port** to the port your app prints when it starts, or make it use the `PORT` variable.
3. The app must listen on `0.0.0.0`, not `localhost`.
4. A React or Vite frontend should use the **Static site** type, not a dev server.

## A catalog service does not open

- Wait a few minutes after installing: the image downloads first.
- Check its state under **Installed**; for **restarting** or **unhealthy** read **Containers → Compose → ⋯ → Logs**.
- "Port is already in use": choose another port.
- Home Assistant and LiveKit need their ports under **Custom ports** when the firewall is on.

## A VPN only app, service or database does not open

- Turn the tunnel on and check **Last handshake** under **Network → VPN**. With no handshake, check the router's rule for UDP 51820.
- **403 Forbidden with the VPN on** — the name must point to 10.88.0.1 with the Cloudflare proxy off. Use https:// only if **HTTPS over the VPN** is on.
- **Name not found** — add the line `10.88.0.1 your.domain` to the computer's hosts file.
- A database has no domain: connect with the **Over the VPN** address on its card.
- No longer VPN only but the domain still does not open: its DNS record may still point to 10.88.0.1.

## After a power cut

1. Core, Docker, apps, databases, the proxy, object storage, the tunnel, the VPN, remote desktop, the firewall and file shares start by themselves. Things you stopped stay stopped.
2. Virtual machines start only with **Autostart** on.
3. A deploy cut off by the power loss is marked failed: **Deploy** again.
4. Set **Restore on AC Power Loss** to **Power On** in the BIOS so the server boots when power returns.
5. If the router got a new IPv6 range, update its IPv6 firewall rules.

## "Not allowed" and code prompts

- "Not allowed": your role does not permit the action. Ask an admin.
- Authenticator codes keep failing: check the phone's clock.

## The disk is full

1. Delete unused images under **Containers → Images**.
2. Delete old VM snapshots and unused ISOs.
3. Check backup folders and database backups. **Server storage** shows which drive is full.

---

[All topics](README.md) · Previous: [Settings, users and security](settings.md)
