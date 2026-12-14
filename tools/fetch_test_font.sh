#!/bin/sh
# Download Noto Sans Devanagari (SIL Open Font License 1.1) into
# third_party/fonts/, with its licence file. The font is test input only. It
# is never committed (third_party/ is git-ignored) and never redistributed.
#
# Usage: tools/fetch_test_font.sh [DEST_DIR]
set -eu

DEST="${1:-third_party/fonts}"
TAG="NotoSansDevanagari-v2.007"
URL="https://github.com/notofonts/devanagari/releases/download/$TAG/$TAG.zip"

mkdir -p "$DEST"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

curl -fsSL "$URL" -o "$TMP/font.zip"
unzip -q "$TMP/font.zip" -d "$TMP/x"
cp "$TMP/x/NotoSansDevanagari/unhinted/ttf/NotoSansDevanagari-Regular.ttf" "$DEST/"
cp "$TMP/x/OFL.txt" "$DEST/OFL.txt"
echo "wrote $DEST/NotoSansDevanagari-Regular.ttf and $DEST/OFL.txt"
