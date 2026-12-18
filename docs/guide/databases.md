# Databases

Managed PostgreSQL, MySQL, MariaDB, MongoDB and Redis. Each database runs in its own container with a generated password, backups, users, metrics, optional TLS encryption and read replicas.

## Your databases

![Databases: Your databases](../images/guide/databases.webp)

- Each card shows status, usage, the connection addresses (password hidden until **Show password**) and **Access**.
- The button at the top of a card stops or starts it; **⋯** holds everything else.

## Create a database

![Databases: Create a database](../images/guide/databases-new.webp)

1. Open **Databases** and click **New database**.
2. Enter a **Name** and pick the **Engine** and **Version**: PostgreSQL 14–17, MySQL 8.0/8.4, MariaDB 10.11/11.4, MongoDB 7.0/8.0 or Redis 7.2/7.4.
3. Optionally set a **Memory limit** (for example 1g).
4. Leave the rest off if only your apps use it.
5. **Reachable from this server's host** adds a **Host port** for tools running on the server.
6. **Also from other computers (LAN, VPN and internet)** opens it wider. Choose **Reachable over** and whether to **Require encryption**. For your own computers only, choose **VPN only** instead.
7. Click **Create**. The user name and password are generated for you.

## Connect your app

1. On the card click the copy icon next to **From apps**.
2. Paste it into your app's **Environment variables** as `DATABASE_URL` (or what your framework expects), save and **Deploy**.
3. Apps reach the database by its container name, so no port needs to be opened.

## More actions (⋯ menu)

![Databases: More actions (⋯ menu)](../images/guide/databases-menu.webp)

- **Restart** — restart the database container.
- **Backups & restore…** — **Back up now** makes a dump; **Restore** puts an earlier one back and replaces the current data. The newest 14 dumps are kept. To import your own dump, copy it into the folder shown.
- **Logs** — the database server log.
- **Health & replication** — connections, size, activity and replica status.
- **Add read replica** / **Remove read replica** — a read-only copy that follows every change, reachable from apps at `tc-db-<name>-replica`.
- **Add user…** (not Redis) — another user with its own password (and, for SQL engines, its own database). The password is shown once: copy it.
- **Switch to version …** — change the engine version on the same data. Back up first. PostgreSQL cannot change major version this way: create a new database and move the data with a dump.
- **Delete** — removes the database and all its data, permanently.

## VPN only databases

Apps on this server keep using the database as before; other computers reach it only through the VPN.

1. Set up the VPN under **Network → VPN** and add each computer there.
2. A database open to other computers with **required** encryption, or with a read replica, must first be set to optional encryption (then give apps the new **From apps** address) or have its replica removed.
3. Tick **VPN only** when creating it, or click **Make VPN only** on its card. A running database restarts once; a stopped one stays stopped.
4. On your computer switch the VPN on and connect with the **Over the VPN** address from the card (10.88.0.1 and the port). No DNS record or router rule for the database is needed.
5. Switch the VPN off: connecting must fail.

## Encrypt connections (TLS)

For databases open to other computers.

1. On the card click **Turn on** next to **Encryption** and confirm. The database restarts once with a self-signed certificate.
2. Click **Copy certificate** and give it to clients that should verify the connection.
3. New public databases **require** encryption. For an older one click **Require**: programs connecting without it are then refused, apps on this server included, so update them with the new **From apps** address.
4. Node.js apps (`pg`, `mysql2`) need the address on the **Node.js** line instead: the connection is encrypted without checking the self-signed certificate.

## Scheduled backups

Go to **Automation → New task**, choose **Back up a database**, pick the database and how often.

---

[All topics](README.md) · Previous: [Catalog: LiveKit (video calls)](catalog-livekit.md) · Next: [Containers](containers.md)
