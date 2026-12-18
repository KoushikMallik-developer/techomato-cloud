# System

Keep Techomato Cloud up to date, repair or roll back an installation, and set up email for alerts.

## Update Techomato Cloud

![System: Update Techomato Cloud](../images/guide/system-updates.webp)

1. Open **System → Updates & repair**.
2. The card shows the versions and whether an update exists. The server checks once an hour; **Check for updates** asks now.
3. Click **Install update**. A normal `sudo apt upgrade`, or the **Update Techomato Cloud** task, does it too.
4. Close the app and open it again afterwards.
5. Server setup then runs by itself; read it under **Last server setup log**.
6. **Repair** reinstalls missing pieces and restarts Core without touching your data.
7. **Reboot server** restarts the whole machine, for admins only. Everything on it is offline for a few minutes, and virtual machines come back only if their autostart is on. Podman containers may stay off: start them by hand. It is refused while a backup, a restore, an update or a repair is running.
8. To go back, choose a release under **Roll back** and click **Roll back**. The five newest releases are available.

## Email for alerts

![System: Email for alerts](../images/guide/system-email.webp)

1. Open **System → Email alerts**.
2. Enter the **SMTP server** (`smtp://host:587` or `smtps://host:465`), **Username**, **Password**, **From address** and **Default recipients**.
3. Click **Save**, then **Send test email**.
4. Most providers need an SMTP key or app password, not your account password. **Brevo**: `smtp://smtp-relay.brevo.com:587`, Username = the **Login** under SMTP & API → SMTP, Password = an **SMTP key** (starts with xsmtpsib-). **Gmail**: `smtps://smtp.gmail.com:465` with an app password.
5. The **From address** must be a sender your provider has verified.

## Email about everything

Switch on **Email me about everything** and **Save** to get an email for every change made in the app, every deploy, backup and task run, successes too, and when a container crashes or restarts by itself (at most one an hour per container). Checks that find nothing stay quiet. Expect many emails. A crash while Core is not running is missed, and app cron jobs and terminal commands are not emailed.

## If the test email fails

- **curl: (67) Login denied** — the provider refused the username or password. Make a new SMTP key, copy the Login exactly, and check SMTP is enabled for your account.
- To receive mail at your domain, use your DNS provider's forwarding, for example **Cloudflare → Email → Email Routing**. A server behind CGNAT cannot receive mail itself.

---

[All topics](README.md) · Previous: [Logs](logs.md) · Next: [Settings, users and security](settings.md)
