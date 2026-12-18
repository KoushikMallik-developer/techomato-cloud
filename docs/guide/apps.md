# Apps

Host websites, APIs and workers straight from Git, a ZIP file, a folder or a Docker image — like Render or Heroku on your own server. Techomato builds the app, runs it in containers, gives it a domain with HTTPS and keeps its deploy history so you can roll back.

## The app list

![Apps: The app list](../images/guide/apps.webp)

Each row shows the app, its address, environment, running instances and last deploy. A green dot means running. Click a row to open the app.

## Create your first app

![Apps: Create your first app](../images/guide/apps-new.webp)

1. Open **Apps** and click **New app**.
2. Enter a **Name** (lowercase letters, digits and dashes). It cannot be changed later.
3. Choose an **Environment** (production, staging, preview or development). It is a label to keep things organised.
4. Pick an **App type** (see "App types" below). **Auto-detect** is chosen at first and suits most projects; a specific type fills in sensible commands and a port.
5. Choose a **Source**: **Git repository**, **ZIP / tarball** or **Folder**. The Docker image type asks for an **Image** instead.
6. For Git: paste the **Repository URL**, set the **Branch**, and if the app lives in a sub-folder, set **Root directory**. Keep **Deploy automatically when the branch gets new commits** on to redeploy on every push.
7. Set the **Port** your app listens on inside the container, and optionally enter **Custom domains** (see "Domains and HTTPS").
8. The rest sits in three sections that open with a click; each shows a summary of what is set: **Build and run** (version, **Install command**, **Build command**, **Start command**; empty means the default shown in grey), **Resources, health and alerts** (**Instances**, **CPU limit**, **Memory limit**, **Health check path**, **Email me when a deploy fails**) and **Variables, workers and cron**.
9. Add **Environment variables and secrets** there, one `KEY=value` per line, for example `DATABASE_URL`. Settings the build needs, such as `VITE_API_URL`, go in **Build variables**: their values can be read in the built website or image, so put no secrets there.
10. Click **Create and deploy**. If something required is missing, the line next to the button says what. Open the app to watch it on the **Deploys** tab.

## App types

- **Node.js** (versions 24, 22, 20; port 3000) — Express, Next.js, NestJS… npm, pnpm or yarn is picked from your lock file.
- **Python** (3.12, 3.13, 3.11; port 8000) — installs `requirements.txt` or `pyproject.toml`. A **Start command** is required, for example `uvicorn main:app --host 0.0.0.0 --port $PORT`.
- **Go** (port 8080) — a custom build command must write the program to `/out/app`.
- **Java · Spring Boot** (21, 25, 17; port 8080) — uses mvnw or gradlew when present and runs the built jar.
- **.NET · ASP.NET Core** (port 8080) — put the .csproj in the root directory.
- **PHP** (8.3, 8.4, 8.2; port 8080) — served by Apache; Composer runs when `composer.json` exists. Set the **Web root** (`public` for Laravel). Hidden folders such as .git are blocked.
- **Ruby** (port 3000) — Rails, Sinatra or any Rack app. Rails needs `SECRET_KEY_BASE`.
- **Static site** — runs the build and serves the **Output folder** (for example `dist`) with nginx. Leave the build command empty for plain HTML. Unknown paths fall back to index.html.
- **Dockerfile** — your own Dockerfile; set its path in **Dockerfile**.
- **Docker image** — a ready image such as `nginx:latest`; no build.
- **Auto-detect** — uses a Dockerfile if there is one, otherwise buildpacks.
- Your app must listen on `0.0.0.0` (not `localhost`) and on the port in the `PORT` variable. The visitor's real address is the first one in the **X-Forwarded-For** header.

## Where the code comes from

- **Git repository** — public repositories work as they are. For a private one, put a token in the address (`https://<token>@github.com/you/app.git`). The token is hidden in logs and removed from the built image.
- **ZIP / tarball** — a .zip or .tar.gz under `/srv` (not `/srv/apps`) on the server, or an https:// link.
- **Folder** — a folder under `/srv` (not `/srv/apps`) on the server, copied at each deploy.
- Building from files on the server needs the admin role.

## The app page: Overview

![Apps: The app page: Overview](../images/guide/apps-overview.webp)

- The cards at the top of **Overview** show the **URL**, type, source, environment, instances, domains, **Access** (everyone or VPN only), HTTPS, auto deploy, variables and the **Deploy webhook**.
- The tiles show **Status**, **CPU**, **Memory**, **Network**, **Requests** per second, **Server errors (5xx)**, the **Live version** and the deploy record. They update every 5 seconds.
- **Containers** lists each instance with its state and usage.
- **Domains** shows what each domain resolves to and whether it points at this server.

## Buttons on the app page

- **Deploy** builds and starts the latest code now.
- **Restart**, **Stop** and **Start** control the app without rebuilding.
- **Settings** opens the same form as when you created it. After saving, click **Deploy** to apply the changes.
- **Preview branch** (Git apps) builds a second copy from another branch.
- **All apps** returns to the list.
- **Delete app** (under **Danger zone**) removes the containers, images and deploy history. Your Git repository is not touched.

## Deploys, logs and errors

![Apps: Deploys, logs and errors](../images/guide/apps-deploys.webp)

- **Deploys** — every deploy with its status (live, building, failed, superseded) and build log. Click a deploy to read its log.
- **Roll back** — click the arrow icon on a superseded deploy to run that version again, without rebuilding. The last five working versions are kept.
- **Runtime logs** — what the app prints while it runs.
- **Errors** — lines that mention errors, exceptions or tracebacks, grouped and counted.
- **Cron jobs** — each job with its last run; **Last output** shows what it printed.
- To let an app shut down cleanly on deploys, start it directly (`node server.js`) rather than through `npm start`.

## Scaling and health

- **Instances** runs several copies behind the proxy for more capacity.
- **CPU limit** (for example 1.5) and **Memory limit** (for example 512m) stop one app from slowing the whole server.
- **Health check path** (for example /health) — a new version takes traffic only once this path answers, and unhealthy instances stop receiving requests. If a deploy fails, the previous version keeps running.

## Workers and cron jobs

- **Background workers** run extra processes from the same build, such as a queue consumer. One per line: `queue = node worker.js`.
- **Cron jobs** run a command on a schedule in a fresh container. One per line: `name | every N minutes | command`, for example `cleanup | 1440 | node cleanup.js`.

## Domains and HTTPS

1. Make sure the internet can reach ports 80 and 443 (see the **Network** topic).
2. In the app's settings enter the domain under **Custom domains**, one per line.
3. Under **Point the domains at this server** choose: **IPv6** (AAAA record, proxied by Cloudflare; works behind CGNAT), **IPv4** (A record; needs a real public IP and forwarded ports), **Both**, or **I manage DNS myself**.
4. With **Automatic DNS (Cloudflare)** set up, Techomato creates the records. Otherwise create the record shown under the choice at your DNS provider: Type · Name · Value · Cloudflare proxy.
5. Keep **Automatic HTTPS** on, save, then **Deploy**. A free Let's Encrypt certificate is issued and renewed by itself, and http:// is redirected to https://.
6. Check **Network → Domains & DNS**: **Points here** shows a tick when it works. `www.example.com` needs its own record and its own line in the app.

## VPN only apps

Tick **VPN only** in an app's settings and only devices connected to this server's VPN can open it, from home or anywhere else. Everyone else gets "Forbidden". Each app has its own switch.

## Set up a VPN only app

1. Set up the VPN once, under **Network → VPN**, and add each phone or laptop (see the **VPN** topic). Behind CGNAT (Jio, Airtel) click **Use IPv6**, allow UDP 51820 to the server's IPv6 in the router's IPv6 firewall, and connect from a network that has IPv6.
2. In the app's settings enter a **Custom domain** (for example admin.example.com) and tick **VPN only**.
3. Give the domain an **A record**: Value 10.88.0.1, Cloudflare proxy **DNS only** (grey cloud). With automatic DNS on, Techomato creates it for you; otherwise (or with **Create and update the DNS record automatically** off) add it yourself and delete other A/AAAA records of that name.
4. For https:// turn on **HTTPS over the VPN** (see "HTTPS over the VPN").
5. Click **Save**. The restriction applies at once to a running app; if you also changed other settings, click **Deploy**.
6. Switch the tunnel on in the WireGuard app and open your domain: with `https://` if **HTTPS over the VPN** is on, otherwise `http://` (the VPN already encrypts the traffic).
7. Check it: switch the VPN off and open the address again. It must not open. To test the block itself, on another computer in your network run `curl -i -H "Host: admin.example.com" http://SERVER_LAN_IP/` and expect **403 Forbidden**.

## HTTPS over the VPN

A VPN only app or catalog service can have a real certificate, so browsers show the padlock and stop switching addresses. Let's Encrypt cannot visit a VPN address, so it checks a temporary DNS record that your server creates in Cloudflare.

1. Under **Network → Domains & DNS** save a Cloudflare API token (the **Edit zone DNS** template, for your domain). To manage records yourself, turn **Create and update DNS records automatically** off; the token is still used for certificates.
2. In the app's settings (or the catalog service's **Settings**) turn on **VPN only** and then **HTTPS over the VPN**, and click **Save**.
3. Wait a minute or two for the first certificate, then open `https://` and your domain with the VPN on. `http://` redirects there.
4. The certificate renews by itself while the token stays saved. **Removing the token stops HTTPS over the VPN at once**, including a VPN only Vaultwarden. If a certificate is not issued, read **Containers → techomato-traefik → Logs**.

- The domain must be in the Cloudflare account of the token.
- Public certificate logs list the domain name. The app itself stays private.
- HTTPS does not help if the device cannot look up the name: see "VPN only: if it does not open".
- After turning **HTTPS over the VPN** off, browsers may keep going to `https://` because they remember the redirect: clear the browser's cached data.

## VPN only: if it does not open

- **403 Forbidden with the VPN on** — the name does not point to 10.88.0.1, or the Cloudflare proxy (orange cloud) is on.
- **Name not found** — some routers refuse public names that point to private addresses. Add the line `10.88.0.1 admin.example.com` to the computer's hosts file.
- **Nothing happens** — check **Last handshake** under **Network → VPN**.
- Browser features that need HTTPS (camera, microphone, some logins and secure cookies) work only with **HTTPS over the VPN** on.
- Server-to-server calls to a VPN only domain are refused unless they come from a VPN address, and a public website cannot use a VPN only backend for visitors without the VPN.
- The switch covers the app's domains. It does not cover a load balancer or custom port you point at the same app yourself. Catalog services and databases have their own **VPN only** switch; Compose projects you wrote yourself have none.
- Preview apps copy the setting when you create them. Ticking the box later does not change previews that already exist: tick it on each of them too.

## Preview a branch

1. Open an app built from Git and click **Preview branch**.
2. Enter the **Branch to preview** and click **Create preview**. A separate preview app is built from that branch and appears in the list.
3. Delete the preview app when you are done with it.

## Deploy from CI or GitHub (webhook)

1. Open the app. The **Deploy webhook** card shows a secret path.
2. Send an HTTP POST to that path from your CI pipeline or Git host. The app deploys.
3. It works on the server itself, or over the VPN when the remote API is on (**System → Settings → API keys**). Keep the path secret — anyone with it can trigger deploys.

---

[All topics](README.md) · Previous: [Monitor](monitor.md) · Next: [App catalog](catalog.md)
