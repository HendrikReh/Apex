#!/bin/sh
# Takes off-screen pictures: tools/shoot.sh SECONDS VIEW[:SYSTEM] ...
# Prints shader and engine errors, which Bevy otherwise buries in its log.
cd "$(dirname "$0")/.." || exit 1
bin=${APEX_BIN:-./target/debug/apex}
at=$1; shift
for v in "$@"; do
  sys=${v#*:}; [ "$sys" = "$v" ] && sys=
  echo "== $v"
  env APEX_VIEW="${v%%:*}" ${sys:+APEX_SYSTEM="$sys"} APEX_SHOTS="$at" perl -e 'alarm 90; exec @ARGV' "$bin" 2>&1 |
    sed 's/\x1b\[[0-9;]*m//g' | grep -E 'ERROR|WARN|error|panicked|note at| say: |-->|^ *[0-9]+ \||\^\^|ms per frame' | awk '!seen[$0]++' | cut -c1-260 | head -30
done
