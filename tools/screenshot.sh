#!/bin/bash
# Screenshot the app on Linux without opening a window on the desktop: runs it
# in a hidden KWin session and captures that with Spectacle (needs KDE).
#
#   tools/screenshot.sh out.png [NAME=value ...]
#   tools/screenshot.sh keys.png FIZZ_DEMO=1 FIZZ_PAGE=keys FIZZ_THEME=dark
#
# WIDTH, HEIGHT (default 1200x860) set the size of the hidden screen, BIN the
# program. App state goes to a temporary folder, so each run starts fresh.
set -eu
out=$(realpath -m "${1:?usage: screenshot.sh out.png [NAME=value ...]}")
shift
bin=$(realpath "${BIN:-$(dirname "$0")/../target/debug/fizz-control}")
tmp=$(mktemp -d)
socket="fizz-shot-$$"
trap 'pkill -f -- "--socket $socket " || true; sleep 0.3; rm -rf "$tmp"' EXIT

{
    echo '#!/bin/bash'
    for pair in "$@"; do printf 'export %q\n' "$pair"; done
    printf 'XDG_DATA_HOME=%q timeout 15 %q &\n' "$tmp/data" "$bin"
    printf 'sleep 3\nspectacle -b -n -f -o %q\n' "$out"
} > "$tmp/run.sh"
chmod +x "$tmp/run.sh"

rm -f "$out"
env -u DISPLAY dbus-run-session -- kwin_wayland --virtual \
    --width "${WIDTH:-1200}" --height "${HEIGHT:-860}" \
    --no-lockscreen --no-global-shortcuts \
    --socket "$socket" "$tmp/run.sh" > "$tmp/log" 2>&1 &
for _ in $(seq 40); do
    sleep 0.5
    if [ -s "$out" ]; then
        sleep 0.3
        echo "$out"
        exit 0
    fi
done
tail -5 "$tmp/log" >&2
echo "No screenshot was made." >&2
exit 1
