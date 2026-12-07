# Automation

Scheduled tasks and alerts: backups, redeploys, restarts, VM start and stop, updates, uptime checks and warnings when CPU, memory or disk run high, with webhook and email notifications.

## Your tasks

![Automation: Your tasks](../images/guide/automation.webp)

- Each row shows the task, schedule, last run and result. Click the result to see the run history.
- The buttons are **Run now**, **Edit** and **Delete**.

## Create a task

![Automation: Create a task](../images/guide/automation-new.webp)

1. Click **New task**.
2. Choose **What** to do and give it a **Name**.
3. Pick the target (database, app, VM or container) if asked.
4. Choose how often: every minute, 5 or 15 minutes, hour, 6 or 12 hours, day or week.
5. Alerts need a **Threshold (%)**; uptime checks need a **URL**.
6. Optionally add a **Webhook** (JSON POST on alerts and failures; Slack, Discord, ntfy…) and **Also email alerts and failures**.
7. Keep **Enabled** on and click **Save**.

## Task types

- **Back up the server (Restic)** and **Back up a database**.
- **Redeploy an app**, **Restart an app**, **Restart a container**.
- **Start a VM**, **Shut down a VM** — for example to run a VM only in work hours.
- **Alert when CPU is high**, **memory is high**, **disk is nearly full**.
- **Uptime check (website or API)** — alerts when the address stops answering with a 2xx or 3xx status, and when it recovers.
- **Install Ubuntu updates**, **Update Techomato Cloud**.

## When you are told

- A CPU, memory or disk alert fires when the value reaches the threshold, and again every hour while it stays there.
- An uptime check tells you when the site goes down and when it comes back. Other tasks tell you when they fail.
- **Run now** alerts at once if the threshold is reached or the site is down.
- Email needs **System → Email alerts**. If an email cannot be sent, the bell says why.
- Alert emails include what failed, the state and last log lines. Passwords and secret variables Techomato knows are masked; anything else your app prints is sent as it is, so choose recipients with that in mind.

---

[All topics](README.md) · Previous: [Backups](backups.md) · Next: [Services](services.md)
