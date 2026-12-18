# Settings, users and security

Theme, who may use the server and with which role, two-step verification, API keys for scripts and remote access, sign-in history and the audit log.

## The Settings tab

![Settings, users and security: The Settings tab](../images/guide/settings.webp)

Choose the **App theme** (**Light**, **Dark** or **System**), see who you are signed in as and the Core version.

## Add a user

1. The person needs an Ubuntu account on the server in the techomato group: `sudo usermod -aG techomato their-username`. They log out and back in once.
2. Under **Users & access** enter the **Ubuntu username**, choose a **Role** and click **Add**.
3. Change a role with the list beside the name; taking away admin asks first. Removing a user makes them a viewer. The only admin cannot be changed or removed: make someone else admin first.
4. **Reset 2FA** helps someone who lost their phone.

## Give a whole Ubuntu group a role

Under **Group roles** enter the **Ubuntu group** and a role, then **Add**. A person gets the highest of their own role and their groups' roles.

## Two-step verification

1. Under **Two-step verification** click **Set up**.
2. Scan the QR code with an authenticator app. If scanning does not work, add an account and type the key shown under it.
3. Enter the 6-digit code and click **Turn on**.
4. Changes now ask for a code every 15 minutes. After 5 wrong codes wait 5 minutes.
5. **Turn off** asks for a current code.

## API keys and remote access

1. Under **API keys** enter a **Key name**, choose a **Key role** and click **Create key**.
2. Copy the key now — it is not shown again.
3. Switch on **Remote API**. It listens at `10.88.0.1:7878`, for VPN devices only.
4. Send the key as a header: `curl -H "Authorization: Bearer tc_..." http://10.88.0.1:7878/api/apps`.
5. Revoke a key with its icon; anything using it stops at once.

## Windows and Android apps

To manage this server from a Windows PC or an Android phone, see the **Windows and Android apps** topic.

## History

- **Sign-in history** — who connected, when, from where and with which role.
- **Audit log** — every change: who did what and the result code (green worked, orange was not allowed).

## Command line

On the server, members of the techomato group can use the `techomato` command: `techomato status`, `techomato apps`, `techomato deploy <app>`, `techomato logs <app>`, `techomato db-backup <database>`, `techomato backup` and more; `techomato help` lists them.

---

[All topics](README.md) · Previous: [System](system.md) · Next: [Windows and Android apps](remote-apps.md)
