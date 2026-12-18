# Home

The overview: is the server healthy, what is running on it and what happened recently. Graphs and details are on **Monitor**.

## What you see

![Home: What you see](../images/guide/home.webp)

- The top card shows the server name, Ubuntu version, kernel, how long it has been up, and **Healthy** or the current warnings.
- **Needs attention** — up to four things to act on, each with a button to where it is fixed, problems (red) before checks (orange): an error alert of the last day that has not recovered (for example an uptime check), a failed deploy, a port the internet cannot reach, once you have run the port test (a port closed over IPv4 but open over IPv6 is fine), a domain whose DNS does not point here, and backups that are not set up, failed or older than a day. When all is well it says **Nothing needs attention**.
- A row with **CPU**, **Memory**, **Storage** of the system disk and **CPU temperature** ("No sensor" if the server has none). The link under it opens **Monitor** for graphs and every sensor.
- **What is running** — how many **Apps**, **Containers** and **Virtual machines** are running, and when the last **Backup** ran. Click a card to open its page.
- **Recent activity** — the last 15 changes, deploys and alerts, newest first. Red entries failed.

## Warnings

The top card warns when CPU is above 90%, memory is above 90%, the system disk is above 90% full, or the CPU is hotter than 85 °C. To be told when you are not looking, add alert tasks under **Automation**.

---

[All topics](README.md) · Previous: [Getting started](start.md) · Next: [Monitor](monitor.md)
