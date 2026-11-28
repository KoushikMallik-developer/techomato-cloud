#!/usr/bin/env bash
# One-command install from source on Ubuntu 24.04 Desktop:
#   sudo ./install.sh
# Builds Techomato Core and the desktop app as .deb packages, installs both,
# then provisions the host with techomato-setup.
set -euo pipefail
[[ $EUID -eq 0 ]] || { echo "Run as root: sudo ./install.sh" >&2; exit 1; }
cd "$(dirname "$0")"
USER_NAME="${SUDO_USER:?run with sudo from your desktop user}"
as_user() { sudo -u "$USER_NAME" -H bash -lc "cd '$PWD' && $*"; }

echo "==> Installing build tools"
apt-get update -q
apt-get install -y -q build-essential curl pkg-config libssl-dev libwebkit2gtk-4.1-dev \
  libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev file
as_user 'command -v cargo >/dev/null || curl -sSf https://sh.rustup.rs | sh -s -- -y'
if ! command -v node >/dev/null || (( $(node -p 'process.versions.node.split(".")[0]') < 20 )); then
  curl -fsSL https://deb.nodesource.com/setup_22.x | bash - && apt-get install -y -q nodejs
fi

echo "==> Building"
as_user 'source ~/.cargo/env && cargo install cargo-deb --locked -q 2>/dev/null || true'
as_user 'source ~/.cargo/env && cd core && cargo deb'
as_user 'source ~/.cargo/env && cd desktop && npm ci && npx tauri build --bundles deb'

echo "==> Installing packages"
apt-get install -y ./core/target/debian/techomato-core_*.deb ./desktop/src-tauri/target/release/bundle/deb/*.deb
techomato-setup "$USER_NAME"
