# Remote desktop

Use the Ubuntu server's graphical desktop from Windows Remote Desktop, Remmina or any RDP app. Found under Network → Remote desktop.

## Turn it on

![Remote desktop: Turn it on](../images/guide/network-remote.webp)

1. Open **Network → Remote desktop**.
2. Enter an **RDP username** and an **RDP password** of 8 or more characters, and click **Enable**.
3. On Windows open Remote Desktop Connection, type the server address and sign in. From outside your home connect the VPN first and use 10.88.0.1.
4. **Update credentials** changes the password; **Disable** turns it off.
5. Enabling opens port 3389 in the firewall (unless you already have a rule for it); disabling closes it. Do not forward 3389 on your router.

---

[All topics](README.md) · Previous: [VPN (WireGuard)](vpn.md) · Next: [Load balancers](balancers.md)
