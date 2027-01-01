#!/bin/bash
# Debian'a Rapido sitesini ve otomatik güncelleyiciyi kurar. Root olarak, bu klasörün içinden çalıştır.
set -euo pipefail
cd "$(dirname "$0")"
apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends caddy curl ca-certificates
id rapido >/dev/null 2>&1 || useradd --system --home-dir /srv/rapido --shell /usr/sbin/nologin rapido
install -d -m 755 /srv/rapido /srv/rapido/releases
chown -Rh rapido:rapido /srv/rapido
install -m 644 Caddyfile /etc/caddy/Caddyfile
install -m 755 rapido-update /usr/local/bin/rapido-update
install -m 644 rapido-update.service rapido-update.timer /etc/systemd/system/
systemctl daemon-reload
systemctl enable -q caddy
systemctl reload-or-restart caddy
systemctl enable -q --now rapido-update.timer
