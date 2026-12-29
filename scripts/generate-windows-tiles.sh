#!/usr/bin/env bash
# Draw the Microsoft Store package's images from the brand icon, into
# apps/desktop/packaging/windows/Images. generate-icons.sh runs it after it
# draws assets/brand/noura-icon-1024.png. Needs ImageMagick.
set -euo pipefail

cd "$(dirname "$0")/.."

out=apps/desktop/packaging/windows/Images
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
rm -f "$out"/*.png
mkdir -p "$out"
magick assets/brand/noura-icon-1024.png -trim +repage "$work/glyph.png"

# draw <file> <width> <height> <glyph width>: the glyph, centered.
draw() {
  magick "$work/glyph.png" -resize "$4x$4" -background none -gravity center \
    -extent "$2x$3" -strip "PNG32:$out/$1"
}

# tile <name> <width> <height> <glyph percentage of the height>
tile() {
  local scale
  for scale in 100 200 400; do
    draw "$1.scale-$scale.png" $(($2 * scale / 100)) $(($3 * scale / 100)) \
      $(($3 * scale * $4 / 10000))
  done
}
tile Square44x44Logo 44 44 88
tile Square71x71Logo 71 71 60
tile Square150x150Logo 150 150 50
tile Wide310x150Logo 310 150 50
tile Square310x310Logo 310 310 50
tile StoreLogo 50 50 80

# The taskbar, the Start menu's list and File Explorer pick an exact size.
# The unplated forms draw no colored square behind the icon.
for size in 16 24 32 48 256; do
  file="Square44x44Logo.targetsize-$size"
  draw "$file.png" "$size" "$size" $((size * 94 / 100))
  cp "$out/$file.png" "$out/${file}_altform-unplated.png"
  cp "$out/$file.png" "$out/${file}_altform-lightunplated.png"
done
