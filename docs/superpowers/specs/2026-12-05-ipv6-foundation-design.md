# IPv4 / IPv6 choice: stage 1, foundation

## Intent
Every reachable service in Techomato Cloud should offer IPv4, IPv6 or both. The server this is for sits
behind CGNAT with a public IPv6 address. Stages: 1 foundation, 2 app catalog (with LiveKit and optional
recording), 3 web apps, load balancers and databases, 4 VPN, storage, shares, remote desktop and containers,
5 virtual machines.

## Approaches
- A choice per service on one shared mechanism (chosen): any mix, consistent everywhere.
- One server-wide setting: much less work, no mixing.
- Instructions only: nothing enforced.

## Stage 1
- Choice values: `ipv4`, `ipv6`, `both`; empty means `both`, so existing data behaves as before.
- Firewall: techomato-setup hooks ufw into Docker's DOCKER-USER chain for IPv6 too. IPv6 inside Docker is
  refused without that hook (without it every published container port is open over IPv6), and below Docker 27.
- Containers: new servers create the `techomato` network with IPv6. Existing servers switch it from
  Network → Internet & HTTPS; containers keep running and lose the network for a few seconds.
- Custom ports carry the choice. The router's IPv6 list shows every port wanting IPv6. UPnP and the outside
  test cover IPv4; check-host.net does not accept IPv6 addresses.
- Public databases made before this stay IPv4 only until their choice is changed.

## Stages 2 to 4
- Catalog: published ports follow the choice; domains get A / AAAA records. LiveKit runs on the host network
  (so it sees the server's IPv6) with a proxy route for its domain; media ports are opened by hand under
  Custom ports. Optional recording adds Egress and a local Redis; recordings are deleted after a chosen number
  of days and left out of backups unless chosen.
- Load balancers (TCP port or DNS records), public databases, object storage and containers created in the app
  carry the choice. The VPN tunnel carries both for devices added from now on.
- A published port on a network without IPv6 is served over IPv6 by docker-proxy and needs a host firewall
  rule, which Custom ports adds.
- Websites and TCP load balancers are let in over IPv6 to the proxy's fixed address only (fd7c:7463:686f::fffe).
- Catalog apps open their published ports over IPv6 themselves, from public addresses (2000::/3).
- Stage 5 (virtual machines) is not done.

## Limits
- A container listening on IPv4 only, published by the user, stops answering over IPv6 after the switch.
- Only containers with private (fc00::/7) IPv6 addresses are protected; Docker networks the user creates with
  public IPv6 subnets are not.
