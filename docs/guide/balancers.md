# Load balancers

Spread traffic over several servers, VMs or containers, with health checks, HTTPS, sticky sessions and rate limiting. Apps already balance across their own instances.

## Your load balancers

![Load balancers: Your load balancers](../images/guide/balancers.webp)

The table shows what each listens on, its backends and live request counts (2xx success, 4xx client errors, 5xx server errors).

## Create a load balancer

![Load balancers: Create a load balancer](../images/guide/balancers-new.webp)

1. Click **New load balancer**.
2. Enter a **Name** and choose the **Type**: **HTTP / WebSocket** or **TCP**.
3. HTTP: enter **Domains**, one per line, and how their DNS record is made. TCP: set the **Port on this server** and **Reachable over**.
4. List the **Backends**, one per line: `http://10.0.0.5:8080` (HTTP) or `10.0.0.5:5432` (TCP).
5. HTTP only: **HTTPS with an automatic certificate**, a **Health check path** (failing backends are taken out), **Sticky sessions** (same visitor, same backend), and a **Rate limit** per visitor address with a **Burst**.
6. Click **Save**.

---

[All topics](README.md) · Previous: [Remote desktop](rdp.md) · Next: [Security](security.md)
