# Backups

Encrypted, incremental backups of the server with restic — to a local disk, another server or cloud storage. Old backups are removed by the rules you set.

## The Backups page

![Backups: The Backups page](../images/guide/backups.webp)

- The top card shows the last backup, its result and the number of snapshots.
- **Back up now** runs one; **Verify** checks the stored data.

## Set up backups

1. Scroll to **Settings**.
2. **Repository** — where backups go: a local path (`/mnt/backup/techomato`), or `s3:…`, `b2:…`, `sftp:user@host:/path`, `rest:https://…`.
3. **Encryption password** — keep a copy somewhere safe. Without it the backups cannot be restored.
4. **What to back up** — one path per line. The default covers `/etc`, `/var/lib/techomato`, Docker volumes, VM images, `/srv` and `/home`.
5. **Exclude** — patterns to skip, one per line (for example `*.tmp`).
6. **Storage credentials** — for cloud destinations, for example `AWS_ACCESS_KEY_ID=…`. Saved values stay hidden; leave empty to keep them.
7. Set **Keep daily**, **Keep weekly** and **Keep monthly**.
8. Click **Save**, then **Back up now**.
9. Back up to a different disk or another place: a backup on the same disk is lost with it.

## Run backups on a schedule

Go to **Automation → New task**, choose **Back up the server (Restic)** and how often, for example every day. The **Schedule** line at the top of **Backups** then shows it; without one it says **Not scheduled** with a button to Automation.

## Restore

1. In **Snapshots** click **Restore** on the backup you want.
2. Keep or change the folder to restore into (by default under `/var/lib/techomato/restore`). Existing files are not touched.
3. Copy back what you need, for example with **Files** or the **Terminal**.
4. Databases from the **Databases** page are dumped before each backup. Virtual machines and databases inside containers are copied as they run: stop them first for a backup you must rely on.

---

[All topics](README.md) · Previous: [Security](security.md) · Next: [Automation](automation.md)
