# Catalog: Gitea (Git hosting)

Host your own Git repositories with pull requests and issues.

## Install

![Catalog: Gitea (Git hosting): Install](../images/guide/catalog-gitea.webp)

1. Click **Install** on the **Gitea** card.
2. Keep port **3000** or change it, and add a **Domain** if you want. SSH for Git is published on port **2222**.
3. Click **Install**, then open the address.

## First setup

1. The install page opens. The defaults are right (SQLite database); click the install button.
2. Register your account at once: **the first account becomes the administrator**.
3. Create a repository, then push: `git remote add origin http://server-ip:3000/you/project.git` and `git push -u origin main`.
4. For SSH, add your public key in your Gitea profile under **Settings → SSH / GPG Keys**, then clone with `git clone ssh://git@server-ip:2222/you/project.git`.

## Good to know

- Anyone who can reach Gitea can register. To stop that, add `- GITEA__service__DISABLE_REGISTRATION=true` under `environment` in **Containers → Compose → ⋯ → Edit**, then **Save & deploy**.
- All data is in `/srv/apps/gitea`.
- Gitea can be the source of your own **Apps**: use its repository address in **Repository URL**.
- The version stays on the 1.22 series until you change it in the Compose file.

---

[All topics](README.md) · Previous: [Catalog: Nextcloud (files and calendar)](catalog-nextcloud.md) · Next: [Catalog: Vaultwarden (passwords)](catalog-vaultwarden.md)
