# Containers

Docker and Podman management: containers, images, volumes, networks, Compose projects, private registries, image updates and container backups.

## The container list

![Containers: The container list](../images/guide/containers.webp)

- Choose **Docker** or **Podman** with **Container engine** at the top right.
- Each row shows name, image, status, ports and live CPU and memory.
- Row buttons: **Start** or **Stop**, **Logs**, and **⋯** with **Restart**, **Pause** or **Resume**, **Open terminal**, **Update image** and **Back up** (Docker only) and **Delete**.
- Containers named `tc-…` and `techomato-…` belong to Apps, Databases and the proxy: manage those from their own pages.

## Run a container

![Containers: Run a container](../images/guide/containers-new.webp)

1. Click **New container**.
2. Enter the **Image** (for example `nginx:latest`) and a **Name**.
3. Add **Port mappings**, one `host:container` per line (`8080:80`), and choose **Publish ports over** IPv4, IPv6 or both.
4. Add **Environment variables** (`KEY=value`) and **Volumes** (`volume-name:/path`). Only admins can mount host folders.
5. Choose a **Restart policy** (with Docker, `unless-stopped` keeps it running after reboots) and optional **CPU limit** and **Memory limit**.
6. Click **Create and start**.

## Images, volumes and networks

![Containers: Images, volumes and networks](../images/guide/containers-images.webp)

- **Images** — type a name into **Image to pull** and click **Pull**; delete unused images to free disk space.
- **Volumes** — data that survives when a container is recreated.
- **Networks** — the networks containers are attached to.

## Compose projects

![Containers: Compose projects](../images/guide/containers-compose.webp)

1. Open the **Compose** tab and click **New project**.
2. Enter a **Project name**, paste your **compose.yaml** and optionally a **.env** file for secrets.
3. Click **Save & deploy**.
4. The **⋯** menu offers **Edit**, **Start**, **Restart**, **Stop**, **Pull latest images**, **Logs** and **Delete** (named volumes are kept). Only admins can create or change projects, because compose files can reach the host.
5. Catalog services appear here too. Projects marked **external** were started outside Techomato and are only listed.
6. Project files are in `/var/lib/techomato/compose`.

## Private registries

1. Open **Registries**.
2. Enter the **Registry** (for example ghcr.io), **Username** and **Password or token**, then **Sign in**.
3. Containers, Compose projects and apps can now pull private images.

## Image updates

On the **Updates** tab click **Check now**. Containers with a newer image show **update available**; click **Update** to pull it and recreate the container.

## Container backups

1. On the **Containers** tab choose **⋯ → Back up**. It saves the container's filesystem and named volumes.
2. To restore, stop the containers using those volumes, then click **Restore** on the **Backups** tab. Files created since the backup are not removed.
3. Then create a container from the restored image.

---

[All topics](README.md) · Previous: [Databases](databases.md) · Next: [Virtual machines](vms.md)
