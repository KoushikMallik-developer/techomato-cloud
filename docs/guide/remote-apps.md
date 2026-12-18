# Windows and Android apps

Manage your server from a Windows PC or an Android phone over your VPN, without remote desktop. Both are remote client apps: nothing is installed on the server for them.

## What they do

- Every page works as it does in the app on the server, including the server terminal, container terminals and virtual machine screens.
- They reach the server only over your VPN, at 10.88.0.1. Nothing new is opened to the internet.
- Each one signs in with its own API key. The role of the key decides what it may do: Viewer, Operator or Admin.
- They have the same version number as the server release they come with.
- When the server cannot be reached, pages show the last saved copy and say so.

## Prepare the server (once per device)

1. Open **Network → VPN** and add the computer or phone. See the **VPN** topic, including what to do behind CGNAT.
2. Open **System → Settings → API keys**, switch on **Remote API** and create a key for that device.
3. Keep the key on screen until the device has it: it is shown once.

## Install on Windows

![Windows and Android apps: Install on Windows](../images/guide/windows-connect.webp)

1. Install WireGuard on the computer and import the VPN configuration from the server.
2. From the releases page on GitHub, download `techomato-cloud-remote-client_…_windows-x64-setup.exe` and run it. Windows warns once because it is not signed: choose **More info**, then **Run anyway**.
3. Turn the VPN on, start Techomato Cloud, paste the key and click **Connect**.

## The Windows app

![Windows and Android apps: The Windows app](../images/guide/windows-app.webp)

- The top bar has the search box, alerts and the window buttons. Drag it to move the window.
- The key is kept in Windows Credential Manager.

## Update the app

1. Open **System → Updates & repair** and click **Check for app updates**. This needs the internet, not the VPN.
2. If a newer version is listed, click **Install app update**. Windows installs it and restarts the app. On Android the system installer opens: tap **Update**.
3. The first time on Android, allow Techomato Cloud to install apps when the settings open, then try again.

## Install on Android

![Windows and Android apps: Install on Android](../images/guide/android-app.webp)

1. Install the WireGuard app on the phone and scan the VPN QR code from the server.
2. On the phone, download `techomato-cloud-remote-client_…_android.apk` from the releases page on GitHub and open it. Android asks to allow installing apps from your browser: allow it.
3. Turn the VPN on, start Techomato Cloud, tap **Scan QR code** and point the camera at the key QR code. You can paste the key instead.

## Using the phone app

- Tap the button at the top left for the menu. Tap outside it, or press Back, to close it.
- The app asks for your fingerprint or screen lock each time it opens, and again after 5 minutes in the background. The phone needs a screen lock.
- The key is kept encrypted by the Android Keystore.
- Stop, restart and delete ask you to confirm first.

## Terminals and VM screens

- The **server terminal**, a container **Open terminal** and a VM **Console** open inside the app. The key must be an **Admin** key.
- First turn on **System → Settings → Two-step verification** in that app, and do it right after creating an admin key, so nobody else who gets the key can set it up. Each open asks for a new code; after one was used, wait for the next.
- On a phone, a row of buttons under the screen gives **Ctrl**, **Esc**, **Tab** and the arrows. For a virtual machine, tap **Keyboard** to type. In a terminal, **Copy** copies the text on the screen.
- On Windows, **Ctrl+Shift+C** copies and **Ctrl+Shift+V** pastes.
- Restarting or updating Core closes the terminal and stops what runs in it. Run updates and long jobs inside `tmux`: type `tmux new`, and `tmux attach` after you connect again.
- A session with nothing happening for 30 minutes is closed.
- A virtual machine made before this version needs to be shut down and started once after you first open its screen.
- Openings and closings are written to the **Audit log**.

## Update or remove

- Update the server first, under **System**. Then install the newer setup file or `.apk` over the old app.
- If the app shows **App … · server …**, the two have different versions: update the older one.
- **System → Settings → Forget this server** removes the key and the saved pages from the device.
- A lost device: delete its key and its VPN device on the server.

## If it does not connect

1. Turn the VPN on and check **Last handshake** under **Network → VPN** on the server.
2. Check that **Remote API** is on under **System → Settings → API keys**.
3. If the app asks for a key again, the old one was deleted: create a new one.

---

[All topics](README.md) · Previous: [Settings, users and security](settings.md) · Next: [Troubleshooting](help.md)
