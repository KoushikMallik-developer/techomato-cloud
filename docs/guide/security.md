# Security

Blocked brute-force attempts, SSH settings, pending Ubuntu security updates and a vulnerability scan for container images.

## What the page shows

![Security: What the page shows](../images/guide/security.webp)

- **Brute-force protection** — addresses blocked after too many failed SSH logins. **Unban** if you blocked yourself.
- **SSH** — port, whether password and root login are allowed, with advice. Best practice: use SSH keys and set `PasswordAuthentication no`.
- **Operating system updates** — pending and security updates and whether automatic security updates are on. **Install updates now** installs them straight away; **Schedule…** opens a new Automation task that installs them during a quiet hour. Waiting security updates also show under **Needs attention** on Home.

## Scan an image for vulnerabilities

1. Enter an **Image to scan** (for example `nginx:latest`, or an app image name from **Containers → Images**).
2. Click **Scan**. The first scan downloads the vulnerability database and takes longer.
3. The table lists high and critical problems, the package, and the version that fixes it. Update the image or rebuild the app to get the fix.

---

[All topics](README.md) · Previous: [Load balancers](balancers.md) · Next: [Backups](backups.md)
