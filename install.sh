#!/usr/bin/env bash
# Installs Techomato Cloud on Ubuntu 24.04 from the signed package repository:
#   curl -fsSL https://koushikmallik-developer.github.io/techomato-cloud/install.sh | sudo bash
# Developers, from a source checkout (builds both .deb packages on this machine):
#   sudo ./install.sh --source
# Either way it then provisions the host with techomato-setup.
set -euo pipefail
[[ $EUID -eq 0 ]] || { echo "Run as root: sudo ./install.sh" >&2; exit 1; }
USER_NAME="${SUDO_USER:?run with sudo from your desktop user}"
REPO="${TECHOMATO_REPO:-https://koushikmallik-developer.github.io/techomato-cloud}"
export DEBIAN_FRONTEND=noninteractive
# setup runs below, where you can watch it, instead of in the background after the package install
export TECHOMATO_NO_AUTO_SETUP=1

if [[ "${1:-}" == --source ]]; then
  cd "$(dirname "$0")"
  as_user() { sudo -u "$USER_NAME" -H bash -lc "cd '$PWD' && $*"; }
  echo "==> Installing build tools"
  apt-get update -q
  apt-get install -y -q build-essential curl pkg-config libssl-dev libwebkit2gtk-4.1-dev \
    libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev file
  as_user 'command -v cargo >/dev/null || curl -sSf https://sh.rustup.rs | sh -s -- -y'
  if ! command -v node >/dev/null || (( $(node -p 'process.versions.node.split(".")[0]') < 20 )); then
    curl -fsSL https://deb.nodesource.com/setup_22.x | bash - && apt-get install -y -q nodejs
  fi
  echo "==> Building and installing"
  bash packaging/techomato-update --here
else
  echo "==> Adding the Techomato package repository"
  apt-get update -q
  apt-get install -y -q curl ca-certificates
  curl -fsSL "$REPO/techomato.gpg" -o /usr/share/keyrings/techomato.gpg
  echo "deb [signed-by=/usr/share/keyrings/techomato.gpg] $REPO ./" > /etc/apt/sources.list.d/techomato.list
  apt-get update -q
  echo "==> Installing"
  apt-get install -y -q techomato-core techomato-cloud
fi
techomato-setup "$USER_NAME"
