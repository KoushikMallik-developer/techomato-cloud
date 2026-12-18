# Network: internet, domains and HTTPS

Everything needed to make your services reachable: checking your connection over IPv4 and IPv6, opening ports, the HTTPS proxy, domains and DNS records, and Cloudflare Tunnel when ports cannot be opened. The Network page has five tabs: Internet & HTTPS, Domains & DNS, Firewall, VPN and Remote desktop.

## The Internet & HTTPS tab

![Network: internet, domains and HTTPS: The Internet & HTTPS tab](../images/guide/network-internet.webp)

It has cards for the reverse proxy, **Connectivity**, **Router port forwarding**, **Custom ports**, **IPv6 for containers**, **Test from the internet** and **Cloudflare Tunnel**.

## Read the Connectivity card

It shows the **Public IP**, **Public IPv6**, **Server IP** (on your network), the **Router's internet IP** and the kind of **Network**. Click **Check again** after changes.

- **Router has your public IP** — good: forwarding ports on this router is enough.
- **Direct** — the server has a public IP itself; ports only need to be open.
- **Two routers** — another router is in front of yours. Forward ports on both, or put the modem in bridge mode.
- **CGNAT** — your provider shares one public IPv4 between customers (common with Jio and Airtel), so nothing reaches you over IPv4. Use IPv6, a Cloudflare Tunnel, or ask for a public IP.

## HTTPS certificates

1. On **Reverse proxy & HTTPS** enter your **Let's Encrypt email** and click **Save**.
2. The proxy (Traefik) starts with your first app. Certificates are requested on the first visit to a domain and renewed by themselves.

## Reach the server over IPv6 (works behind CGNAT)

1. Check that **Connectivity** shows a **Public IPv6** (an address starting with 2…).
2. IPv6 needs no port forwarding, but routers block incoming IPv6. In the router's IPv6 firewall (Jio: **Security → Firewall → IPv6 Firewall Rules → Add new**) add an **Inbound**, **Allow Always** rule with that address as **Destination** for TCP 80 and TCP 443 (and UDP 51820 for the VPN). The **Router port forwarding** card lists the ports.
3. In each app's settings choose **IPv6** under **Point the domains at this server**: an **AAAA** record, **Proxied** in Cloudflare, so visitors with only IPv4 reach you through Cloudflare.
4. In Cloudflare set **SSL/TLS** to **Full** once for the whole domain.
5. If the IPv6 address changes, update the router rules; Automatic DNS updates the records by itself.

## Open ports on the router

1. On **Router port forwarding** switch on **Open ports on the router automatically (UPnP)**.
2. Techomato asks the router for the ports it publishes (web, VPN, TCP load balancers, public databases, custom ports) and renews them every 20 minutes. A green dot means the router accepted.
3. If the router does not answer, turn UPnP on in its settings, or forward the ports by hand to the **Server IP**.

## Custom ports

1. For a service you run yourself, enter the **Port**, **TCP** or **UDP**, **IPv4, IPv6 or both**, and what it is for, then **Add**. It opens in the server's firewall (and on the router with UPnP).
2. With Docker, publish the same number inside and outside (`7000:7000`).
3. The bin icon closes the port again.

## IPv6 for containers

Lets apps see each visitor's real IPv6 address and reach IPv6 services. New servers have it on. Otherwise click **Turn on**: containers lose their network for a few seconds, so do it when nothing is deploying. After updating an older server run `sudo techomato-setup` once first.

## Test from the internet

1. Click **Run test**. Outside services (check-host.net and globalping.io) try each port over IPv4 and IPv6; this sends them your public addresses.
2. Wait up to 30 seconds. Ports 80 and 443 answer only once an app is deployed.
3. Behind CGNAT the IPv4 part fails: look at **Over IPv6**. A failing IPv6 port usually means the router's IPv6 firewall does not allow it yet.

## Domains and DNS records

![Network: internet, domains and HTTPS: Domains and DNS records](../images/guide/network-dns.webp)

**Network → Domains & DNS** lists every domain in use:

- **Record to add** — the exact record: Type · Name · Value · Cloudflare proxy.
- **DNS resolves to** — where the name points right now.
- **Points here** — a tick when it reaches this server. Behind Cloudflare's proxy this needs Automatic DNS to confirm it.
- Many domains can point at the same address: the proxy sends each visitor to the right app by name.

## Automatic DNS (Cloudflare)

1. On **Network → Domains & DNS** find **Automatic DNS (Cloudflare)**.
2. Get a token: open dash.cloudflare.com/profile/api-tokens → **Create Token** → **Use template** next to **Edit zone DNS** → **Zone Resources**: Include · Specific zone · your domain → **Continue to summary** → **Create Token** → **Copy**.
3. Paste the token and click **Save**.
4. Saving an app now creates its record, and every 5 minutes records are moved to the current IP if it changed. **Update now** does it at once; **Remove** deletes the token and leaves the records; HTTPS over the VPN stops working at once.
5. Saving or removing the token restarts the web proxy, so websites drop for a few seconds.
6. To manage records yourself, turn **Create and update DNS records automatically** off. The token stays for HTTPS certificates over the VPN. For one app or service choose **I manage DNS myself**, or, if it is VPN only, turn **Create and update the DNS record automatically** off.
7. Techomato changes only records it created or that already point here. A name pointing elsewhere (including a CNAME) is reported, not overwritten: delete it in Cloudflare if the app should take over.

## Cloudflare Tunnel (no open ports needed)

1. In Cloudflare **Zero Trust → Networks → Tunnels → Create a tunnel**, choose **Cloudflared**, name it and copy the token (the text after `--token`).
2. On **Network → Internet & HTTPS** paste it into **Tunnel token** and click **Connect**. The status turns **running**.
3. In the tunnel's **Public hostname** tab add each domain with service type **HTTP** and URL `techomato-traefik:80`. Cloudflare creates the DNS record, so add no A or AAAA record.
4. In those apps' settings add the domain and turn **off** **Automatic HTTPS**, or the page loops ("too many redirects").
5. The tunnel carries websites only, not the VPN. **Disconnect** removes it.

---

[All topics](README.md) · Previous: [Files](files.md) · Next: [Firewall](firewall.md)
