#!/usr/bin/env bash
# Puts age and rclone on a GitHub runner, in fixed versions and checked. The age that Ubuntu brings may be too old for our keys.
set -euo pipefail
tmp=$(mktemp -d) && cd "$tmp"
curl -sSfLo age.tar.gz https://github.com/FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-linux-amd64.tar.gz
curl -sSfLo rclone.deb https://github.com/rclone/rclone/releases/download/v1.76.1/rclone-v1.76.1-linux-amd64.deb
sha256sum --check --quiet <<'SUMS'
63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd  age.tar.gz
4518e2fe43af85d241153f03e85e0fc16f52d89c07425fc500cfa23b8b59d108  rclone.deb
SUMS
tar xzf age.tar.gz && sudo install age/age age/age-keygen /usr/local/bin/
sudo dpkg -i rclone.deb > /dev/null
age --version && rclone version | sed -n 1p # not head: it closes the pipe too early
