#!/bin/sh
# Take fresh offscreen pictures and preserve the exit status of the game.
cd "$(dirname "$0")/.." || exit 1
exec python3 tools/shoot.py "$@"
