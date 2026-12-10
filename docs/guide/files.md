# Files

A file manager for the server: browse folders and create, edit, rename and delete files. Admins only.

## Browse and edit

![Files: Browse and edit](../images/guide/files.webp)

1. Open **Files**. It starts in `/srv`.
2. **Click** the name of a folder to open it, or use the path bar, the up arrow, or **Go to path…** (type a path and press Enter).
3. **Click** the name of a file to open it in the editor, change it and click **Save**. **Close** asks before throwing away changes you did not save.
4. **New folder** and **New file** create items in the current folder.
5. Use the rename and delete icons on each row. Deleting a folder deletes everything in it.
6. The editor is for text files. To copy large or binary files to the server, use SFTP (for example FileZilla on port 22) or a file share.

## Be careful

This page works as root. Editing system files (for example in `/etc`) can break the server. Back up first.

---

[All topics](README.md) · Previous: [Object storage (S3)](s3.md) · Next: [Network: internet, domains and HTTPS](network.md)
