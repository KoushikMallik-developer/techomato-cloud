# Monitor

A Task Manager for the server: live graphs, every temperature sensor, each core, drive and network interface, history for up to 30 days and the running processes.

## Live performance

![Monitor: Live performance](../images/guide/monitor.webp)

- The page is split into tabs: **Overview**, **Details**, **Processes**, **Sensors & cores**, **Drives & network** and **History**. It opens on the tab you used last.
- **Overview**: the **CPU**, **Memory**, **Network**, **Disk** and **CPU temperature** graphs move every two seconds. A graph per graphics card appears if the server has one.
- **Details**: **System** — uptime, when the server started, load averages, the number of processes and the average CPU speed. **Memory** — what is in use, what programs can still get, the cache Linux gives back when needed, and swap.
- **Sensors & cores**, under **Temperatures** — every sensor the server reports (processor package and cores, NVMe drives, Wi-Fi, motherboard…), hottest first, with the highest reading and the limit where the chip slows down or shuts off. The bar turns orange and red as it nears that limit. None listed? Install `lm-sensors` and run `sudo sensors-detect`.
- **Logical processors** shows each core with its load and current speed, so you can see one busy thread on an otherwise idle server.
- **Hardware** — processor, cores, memory, graphics, whether virtualization (KVM) is ready, the system and the Core version.
- Under each graph, **lowest** and **highest** give its range in numbers.
- **Drives & network**: **Drives** — each mounted drive with how full it is and how fast it reads and writes right now. **Network interfaces** — download and upload speed of each interface (cable, Wi-Fi, VPN, Docker) and the totals since start.

## History and reports

1. Open the **History** tab.
2. Pick **24h**, **7d** or **30d**.
3. The graphs show **CPU**, **Memory**, **Root disk used** and **Network in** over that period. Readings are one-minute averages, kept 31 days.
4. The **Report** card sums up the same period: CPU and memory average and peak (with the time of the peak), disk growth, **Hottest CPU**, data received and sent, deploys, task failures and the uptime of each uptime check.
5. **Reset stats** starts the report figures again from now, on this computer. Nothing is deleted and the graphs keep their history; **Show whole period** brings the old figures back.

## Find a process

1. Open the **Processes** tab. It shows the 15 busiest; **Show all** lists up to 100.
2. Type part of a name, or a PID, into **Filter processes** (for example "postgres").
3. Each row shows the **Name**, **PID**, **CPU**, **Memory** and **User ID**.
4. The page only shows processes. To stop a program, use its own page (Apps, Containers, Services) or the **Terminal**.

---

[All topics](README.md) · Previous: [Home](home.md) · Next: [Apps](apps.md)
