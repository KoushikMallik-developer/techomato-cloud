# VPN (WireGuard)

Reach the server and its private services safely from anywhere, as if you were at home. Found under Network → VPN.

## Set up the VPN

![VPN (WireGuard): Set up the VPN](../images/guide/network-vpn.webp)

1. Open **Network → VPN**.
2. Check **Public address of this server** — your public IP or a domain that points to it. **Use IPv4** and **Use IPv6** fill in the server's addresses; behind CGNAT choose **Use IPv6**. Click **Set up VPN**.
3. Over IPv4, forward UDP 51820 on the router to the server.
4. Over IPv6, add an **Inbound**, **Allow Always** rule for UDP 51820 to the server's IPv6 address in the router's IPv6 firewall. The phone or laptop must have IPv6 too: mobile data and phone hotspots usually do; some office or hotel Wi-Fi does not.
5. Changing the address later affects only devices added afterwards: remove and add the others again.

## Add a phone or laptop

1. Install the WireGuard app on the device (wireguard.com/install).
2. Type a name into **Add a device** and click **Add**.
3. On a phone tap **+** in WireGuard and scan the QR code. On a computer click **Copy**, create an empty tunnel or a `.conf` file with the text, and import it.
4. The configuration holds the device's private key and is shown only once. Use one device entry per device.
5. Switch the tunnel on. **VPN devices** shows its **Last handshake** and **Traffic**.
6. Remove a lost device with its remove icon; it can no longer connect.

## What you can reach

- The server is at **10.88.0.1**: SSH, file shares, remote desktop, and published ports.
- Only traffic to the VPN addresses goes through the tunnel; the rest of your browsing is unchanged.
- Apps, catalog services and databases each have a **VPN only** switch, so that only devices on this VPN can reach them.

---

[All topics](README.md) · Previous: [Firewall](firewall.md) · Next: [Remote desktop](rdp.md)
