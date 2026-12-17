#!/bin/sh
# Add Fizz control to the application menu, with its icon, for this user only.
#
#   linux/install-desktop.sh [path to fizz-control]
#
# Without a path it uses the program next to this folder (a downloaded release)
# or target/release (a source checkout). To undo, delete the files it lists.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# -gt 0 ]; then
    bin=$1
elif [ -x "$here/../fizz-control" ]; then
    bin=$here/../fizz-control
else
    bin=$here/../target/release/fizz-control
fi
if [ ! -x "$bin" ]; then
    echo "No program at $bin. Build it with cargo build --release, or give its path." >&2
    exit 1
fi
bin=$(realpath "$bin")
data=${XDG_DATA_HOME:-$HOME/.local/share}

for png in "$here"/icons/*.png; do
    size=$(basename "$png" .png)
    icon=$data/icons/hicolor/${size}x$size/apps/fizz-control.png
    install -Dm644 "$png" "$icon"
    echo "$icon"
done
entry=$data/applications/fizz-control.desktop
mkdir -p "$data/applications"
while IFS= read -r line; do
    case $line in
        Exec=*) printf 'Exec="%s"\n' "$bin" ;;
        *) printf '%s\n' "$line" ;;
    esac
done < "$here/fizz-control.desktop" > "$entry"
echo "$entry"
