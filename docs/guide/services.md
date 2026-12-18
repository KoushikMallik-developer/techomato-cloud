# Services

The background services (systemd units) on Ubuntu: Docker, SSH, Samba, the VPN and everything else.

## Manage a service

![Services: Manage a service](../images/guide/services.webp)

1. Type into **Find a service** to filter; **Running only** hides stopped ones.
2. Each row shows **Status** and whether it starts at boot (**Startup**).
3. Use **Start** or **Stop** on the row.
4. The **⋯** menu has **Restart**, **Reload configuration**, **Start at boot** and **Don't start at boot**.

## Be careful

Stopping docker, ssh or techomato-core can make apps, remote access or this app stop working.

---

[All topics](README.md) · Previous: [Automation](automation.md) · Next: [Logs](logs.md)
