# Logs

The system journal: messages from every service on the server, searchable and live.

## Find a problem

![Logs: Find a problem](../images/guide/logs.webp)

1. Optionally type a **Service** name (for example `docker.service`).
2. Type words into **Search messages**.
3. The list starts at **Warning and above**. Set **Minimum level** to **Error and above** for failures only, or **Info and above** for everything.
4. With **Live** on, new lines appear by themselves; the newest is at the top. Turn it off to read without the list moving. Errors are red, warnings orange.
5. Up to 500 matching lines are shown.

## App logs

Logs of your apps are on each app's page (**Runtime logs** and **Errors**); container, Compose and database logs are in their own menus.

---

[All topics](README.md) · Previous: [Services](services.md) · Next: [System](system.md)
