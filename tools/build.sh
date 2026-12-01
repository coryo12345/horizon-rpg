#!/usr/bin/env bash
# Builds the native mod into the "RPG Dev" launcher instance (the real compile check: the launcher
# compiles mod/ against its prebuilt SDK for the pinned Horizon build).
set -euo pipefail
cd "$(dirname "$0")/.."
LAUNCHER="${HORIZON_LAUNCHER:-/c/Users/Cory/AppData/Local/Programs/Horizon Launcher/horizon-launcher.exe}"
"$LAUNCHER" native-build mod --instance "${RPG_INSTANCE:-rpg-dev}" "$@"
