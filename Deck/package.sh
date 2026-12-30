#!/bin/sh
set -eu
cd "$(dirname "$0")"
./fetch-icons.sh
DECK_DEMO_OUTPUT="../Studio Demo.deck" cargo test --locked showcase::tour_survives_save
profile="release"
if [ "${1:-}" = "--debug" ]; then
    profile="debug"
    cargo build --locked
else
    cargo build --locked --release
fi
app="../Deck Studio.app"
mkdir -p "$app/Contents/MacOS"
mkdir -p "$app/Contents/Resources"
cp -R assets "$app/Contents/Resources/"
cp Info.plist "$app/Contents/Info.plist"
cp "${CARGO_TARGET_DIR:-target}/${profile}/deck" "$app/Contents/MacOS/DeckStudio.next"
mv "$app/Contents/MacOS/DeckStudio.next" "$app/Contents/MacOS/DeckStudio"
cp lucide/LICENSE "$app/Contents/Resources/Lucide-LICENSE.txt"
cp vendor/gpui/LICENSE-APACHE "$app/Contents/Resources/GPUI-LICENSE.txt"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
