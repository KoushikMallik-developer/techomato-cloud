# Firewall

Control which ports of the server are open. Found under Network → Firewall.

## Turn the firewall on

![Firewall: Turn the firewall on](../images/guide/network-firewall.webp)

Use the switch at the top. Turning it on keeps SSH, HTTP/S, RDP and WireGuard open so you are not locked out; turning it off asks first, because every port then becomes reachable. Rules from Anywhere apply to IPv4 and IPv6; a rule limited to an IPv4 range applies to IPv4 only.

## Add a rule

1. Choose the **Action**: allow, deny, reject (refuse with an answer) or limit (block addresses that connect too often; good for SSH).
2. Enter the **Port** (`22`, or a range such as `6000:6100`) and **Protocol**.
3. Optionally restrict **From** to an address or range (for example `192.168.1.0/24`) and add a **Note**.
4. Click **Add rule**. The bin icon deletes a rule.

## Important

Ports published by Docker containers **bypass** this firewall. Keep databases private or bound to the server only, and publish container ports with care.

---

[All topics](README.md) · Previous: [Network: internet, domains and HTTPS](network.md) · Next: [VPN (WireGuard)](vpn.md)
