# Catalog: Jellyfin (media)

Your own streaming service: watch your films and series and play your music in a browser, on phones and on TVs.

## Install

![Catalog: Jellyfin (media): Install](../images/guide/catalog-jellyfin.webp)

1. Click **Install** on the **Jellyfin** card.
2. Keep the name `jellyfin` and port **8096**, or change them. Add a **Domain** if you want to watch from outside your home.
3. Click **Install**, then open the address shown.

## First setup

1. Choose your language, then create the administrator user and password. Jellyfin has no generated password: do this immediately.
2. Copy your media to `/srv/apps/jellyfin/media` on the server, for example with `sudo cp -r ~/Movies /srv/apps/jellyfin/media/`.
3. In the wizard (or later in **Dashboard → Libraries**) add a library and choose the folder `/media` or a sub-folder of it. Inside Jellyfin your media folder is `/media`.
4. Pick the content type (Movies, Shows, Music), finish the wizard and sign in.
5. Install the Jellyfin app on your phone or TV and enter the same address.

## Good to know

- Folders: `config` (settings and users), `cache` and `media`, all under `/srv/apps/jellyfin`.
- Video conversion (transcoding) uses the CPU; a graphics card is not passed to the container.
- A large media library makes backups large. Add it to **Exclude** under **Backups** if you keep another copy.

---

[All topics](README.md) · Previous: [App catalog](catalog.md) · Next: [Catalog: Nextcloud (files and calendar)](catalog-nextcloud.md)
