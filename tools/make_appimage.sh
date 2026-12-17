#!/bin/bash
# Build dist/Fizz_control-x86_64.AppImage: the app in one file that runs
# without installing.
#
#   tools/make_appimage.sh              build the program, then pack it
#   tools/make_appimage.sh --stage-only stop before packing (downloads nothing)
#
# Packing needs two files from the AppImage project. They are downloaded once
# into target/appimage/tools and checked against the sums below.
#
# The file uses the system's own C library, udev and graphics drivers, so it
# runs on this distribution or newer ones, not on older ones.
set -euo pipefail
cd "$(dirname "$0")/.."

work=target/appimage
tools=$work/tools
dir=$work/AppDir
out=dist/Fizz_control-x86_64.AppImage
base=https://github.com/AppImage

fetch() { # file, url, sha256
    if [ ! -f "$tools/$1" ]; then
        mkdir -p "$tools"
        curl -fL --progress-bar -o "$tools/$1.part" "$2"
        mv "$tools/$1.part" "$tools/$1"
    fi
    echo "$3  $tools/$1" | sha256sum --check --quiet
}

cargo build --release --bin fizz-control

rm -rf "$dir"
install -Dm755 target/release/fizz-control "$dir/usr/bin/fizz-control"
install -Dm644 linux/fizz-control.desktop "$dir/usr/share/applications/fizz-control.desktop"
for png in linux/icons/*.png; do
    size=$(basename "$png" .png)
    install -Dm644 "$png" "$dir/usr/share/icons/hicolor/${size}x$size/apps/fizz-control.png"
done
cp linux/fizz-control.desktop "$dir/"
cp linux/icons/256.png "$dir/fizz-control.png"
ln -s fizz-control.png "$dir/.DirIcon"
ln -s usr/bin/fizz-control "$dir/AppRun"
if [ "${1:-}" = --stage-only ]; then
    echo "$dir"
    exit 0
fi

fetch appimagetool "$base/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage" \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
fetch runtime "$base/type2-runtime/releases/download/20251108/runtime-x86_64" \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$tools/appimagetool"

mkdir -p dist
ARCH=x86_64 "$tools/appimagetool" --no-appstream --runtime-file "$tools/runtime" "$dir" "$out"
echo "$out"
