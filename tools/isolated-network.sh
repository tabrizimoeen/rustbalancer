#!/usr/bin/env bash
# Invoked as root by the WSL wrapper, inside a fresh network namespace.
set -euo pipefail
ip link set lo up
linux_user="$1"
shift
export RUSTBALANCER_ISOLATED_NETWORK=1
exec runuser -u "$linux_user" -- "$@"
