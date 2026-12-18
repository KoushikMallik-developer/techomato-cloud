# Server storage

See every drive and disk and its health, manage LVM volumes, check software RAID and view network interfaces.

## What you see

![Server storage: What you see](../images/guide/storage.webp)

- **Drives** — mounted file systems and how full they are.
- **Physical disks** — model, SSD or HDD, size, SMART **Health**, temperature and hours powered on. Replace a disk that shows **FAILING**.
- **Software RAID** — status of mdadm arrays, shown when there are any.
- **Network interfaces** — each network card with its addresses and traffic.

## LVM volumes

Shown when the server has an LVM volume group.

1. On the volume group click **New volume**, enter a name and a size (for example 20G). It is mounted at `/srv/<name>`.
2. **Resize** grows a volume and its filesystem.
3. **Snapshot** takes a point-in-time copy (5 GB of change space) before changes.

---

[All topics](README.md) · Previous: [Virtual machines](vms.md) · Next: [File shares](shares.md)
