# Virtual machines

Run full operating systems (Linux, Windows…) with KVM. Install from an ISO or start from a cloud image, open the console, take snapshots, clone, pass through a GPU and move VMs between servers.

## The VM list

![Virtual machines: The VM list](../images/guide/vms.webp)

- Each row shows state, vCPUs, memory, live usage, IP address and autostart.
- **Shut down** or **Start**, **Console** (the VM's screen), and **⋯** for the rest.

## Get an installer

1. Scroll to **ISO & cloud image library**.
2. Paste a link into **ISO download URL**: an installer `.iso`, or a cloud image (`.img` / `.qcow2`).
3. Click **Download** and wait until it finishes. You can also copy files into `/var/lib/techomato/isos`.
4. VMs made from a cloud image keep reading it, so it can not be deleted while one exists, and a newer download needs a new file name.

## Create a VM

![Virtual machines: Create a VM](../images/guide/vms-new.webp)

1. Click **New VM**.
2. Enter a **Name**, **vCPUs**, **Memory (MB)** and **Disk (GB)**.
3. Under **Install from** choose **ISO installer** or **Cloud image (cloud-init)**.
4. For an ISO pick the **ISO image**. For a cloud image pick it and paste your **SSH public key** so you can log in.
5. Optionally choose the **Operating system** to tune the virtual hardware.
6. Leave **UEFI firmware** on unless an old system needs legacy BIOS.
7. Click **Create**, then open **Console** to install or log in.

## More actions (⋯ menu)

- **Restart**, and **Force stop** (like pulling the plug; unsaved data is lost).
- **Clone…** and **Mark as template** — only while the VM is shut down.
- **Enable autostart** — start the VM when the server boots.
- **Delete** — removes the VM and all its disks. This cannot be undone.

## Snapshots

1. Choose **⋯ → Snapshots…**.
2. Type a **Snapshot name** and click **Take snapshot** before a risky change.
3. **Revert** returns to that moment; the current state is lost. Delete old snapshots to free space.

## GPU passthrough

1. Enable VT-d or AMD-Vi in the BIOS. If the dialog says IOMMU is off, add the kernel options it shows and reboot.
2. Shut the VM down.
3. Choose **⋯ → GPU passthrough…** and **Attach** the GPU and its audio function.
4. Start the VM and install the driver inside it. **Detach** gives the GPU back to the server.

## Move to another server

1. The other server needs Techomato Cloud (libvirt) and must accept SSH from this server's root account.
2. Choose **⋯ → Move to another server…**, enter the **Destination** (for example `root@10.0.0.20`).
3. Keep **Live** on to move it while running, then click **Move** and watch the log. Disks are copied, so it takes a while.

---

[All topics](README.md) · Previous: [Containers](containers.md) · Next: [Server storage](storage.md)
