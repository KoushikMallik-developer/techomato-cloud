# Home

The dashboard: the health of the server at a glance and what happened recently.

## What you see

![Home: What you see](../images/guide/home.webp)

- The top card shows the server name, Ubuntu version, kernel, how long it has been up, and **Healthy** or the current warnings.
- **CPU** with the load averages, **Memory**, **Network** (download and upload), **Disk I/O**, **Storage** of the system disk and **Swap**. They update every few seconds.
- **Workloads** — how many containers and virtual machines are running, the **CPU temperature** ("No sensor" if the server has none) and any graphics cards.
- **Recent activity** — the last 15 changes, deploys and alerts, newest first. Red entries failed.
- **Hardware** — processor, cores, memory, graphics, whether virtualization (KVM) is ready, architecture and Core version.

## Warnings

The top card warns when CPU is above 90%, memory is above 90%, the system disk is above 90% full, or the CPU is hotter than 85 °C. To be told when you are not looking, add alert tasks under **Automation**.

---

[All topics](README.md) · Previous: [Getting started](start.md) · Next: [Monitor](monitor.md)
