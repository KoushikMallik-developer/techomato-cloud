# Monitor

A Task Manager for the server: live performance graphs, every processor core, history for up to 30 days and the running processes.

## Live performance

![Monitor: Live performance](../images/guide/monitor.webp)

- The **CPU**, **Memory** and **Network** graphs move every two seconds. A graph per graphics card appears if the server has one.
- **Logical processors** shows each core separately, so you can see one busy thread on an otherwise idle server.

## History and reports

1. Scroll to **History & reports**.
2. Pick **24h**, **7d** or **30d**.
3. The graphs show **CPU**, **Memory**, **Root disk used** and **Network in** over that period. Readings are one-minute averages, kept 31 days.
4. The **Report** card sums up the same period: CPU and memory average and peak (with the time of the peak), disk growth, **Hottest CPU**, data received and sent, deploys, task failures and the uptime of each uptime check.
5. **Reset stats** starts the report figures again from now, on this computer. Nothing is deleted and the graphs keep their history; **Show whole period** brings the old figures back.

## Find a process

1. Scroll to **Processes**.
2. Type part of a name, or a PID, into **Filter processes** (for example "postgres").
3. Each row shows the **Name**, **PID**, **CPU**, **Memory** and **User ID**.
4. The page only shows processes. To stop a program, use its own page (Apps, Containers, Services) or the **Terminal**.

---

[All topics](README.md) · Previous: [Home](home.md) · Next: [Apps](apps.md)
