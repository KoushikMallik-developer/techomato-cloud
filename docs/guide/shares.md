# File shares

Share folders on this server with Windows, macOS and Linux computers on your network or VPN.

## Your shares

![File shares: Your shares](../images/guide/shares.webp)

The table lists each share with its folder, protocols and who may use it. Use the pencil to edit; the bin stops sharing but keeps the files.

## Share a folder

![File shares: Share a folder](../images/guide/shares-new.webp)

1. Click **New share**.
2. Enter a **Name** and the **Folder** (under `/srv/`).
3. For Windows and macOS switch on **SMB** and list the **Allowed Ubuntu users**. Leaving it empty allows guests.
4. For Linux switch on **NFS** and enter the **Allowed clients** (an address or range such as `192.168.1.0/24`).
5. Tick **Read only** if people should not change files, then **Save**.
6. Each SMB user needs an SMB password: click **SMB password**, enter the username and a password of 8 or more characters.

## Open the share

- **Windows**: type `\\server-ip\share-name` in File Explorer.
- **macOS**: Finder → Go → Connect to Server → `smb://server-ip/share-name`.
- **Linux (NFS)**: `sudo mount server-ip:/srv/folder /mnt`.
- Away from home, connect the VPN and use 10.88.0.1 as the address. Do not open file sharing ports to the internet.

---

[All topics](README.md) · Previous: [Server storage](storage.md) · Next: [Object storage (S3)](s3.md)
