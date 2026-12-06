#!/usr/bin/env bash
# Regenerate the Noura app, favicon, and social assets from the brand source.
#
# The brand source is the N glyph on a flat background. This script keys that
# background out, keeps the glyph, and builds the platform assets:
#
#   * a layered `AppIcon.icon` for macOS 26 and later, compiled to `Assets.car`
#     with `actool`, so the system draws the squircle, background, and
#     light/dark/tinted appearances
#   * full-bleed PNG and Windows icons for the desktop packages, in
#     apps/desktop/icons
#   * favicon, apple-touch-icon, and logo for the website
#
# Requires ImageMagick, and the Apple toolchain (`actool`) for the macOS icon.
# Without `actool`, macOS falls back to a flat icon.icns built with
# `iconutil`, or keeps the checked-in one.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
source_png="$root/assets/brand/noura-logo.png"
icons_dir="$root/apps/desktop/icons"
app_icon="$root/assets/macos/AppIcon.icon"
source_background='#FDFAFD'

if [ ! -f "$source_png" ]; then
	echo "missing brand source: $source_png" >&2
	exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# 1. Key the flat background out of the glyph.
magick "$source_png" -fuzz 10% -transparent "$source_background" "$work/glyph.png"

# 2. Full-bleed master for non-Apple platforms and the web. Fit the glyph
#    inside ~75% of the canvas so it keeps a clear margin.
magick "$work/glyph.png" -trim +repage -resize 760x760 "$work/glyph-fit.png"
magick -size 1024x1024 xc:none "$work/glyph-fit.png" -gravity center \
	-composite "$root/assets/brand/noura-icon-1024.png"
master="$root/assets/brand/noura-icon-1024.png"
for size in 32 64 128; do
	magick "$master" -resize "${size}x${size}" "$icons_dir/${size}x${size}.png"
done
magick "$master" -resize 256x256 "$icons_dir/128x128@2x.png"
magick "$master" -define icon:auto-resize=256,128,64,48,32,16 "$icons_dir/icon.ico"

# 3. macOS layered icon: the glyph on the Apple grid, no mask and no baked
#    background, so the system supplies both.
mkdir -p "$app_icon/Assets"
magick "$work/glyph.png" -trim +repage -resize 800x800 "$work/glyph-macos.png"
magick -size 1024x1024 xc:none "$work/glyph-macos.png" -gravity center \
	-composite "$app_icon/Assets/noura-n.png"
cat > "$app_icon/icon.json" <<'JSON'
{
	"groups": [
		{
			"layers": [
				{
					"image-name": "noura-n.png",
					"name": "N"
				}
			],
			"name": "N"
		}
	],
	"supported-platforms": {
		"squares": ["macOS"]
	}
}
JSON

actool="$(xcrun --find actool 2>/dev/null || true)"
if [ -n "$actool" ]; then
	mkdir -p "$work/iconcar"
	"$actool" "$app_icon" --compile "$work/iconcar" --platform macosx \
		--minimum-deployment-target 15.0 --app-icon AppIcon \
		--include-all-app-icons \
		--output-partial-info-plist "$work/iconcar/partial.plist" >/dev/null
	cp "$work/iconcar/Assets.car" "$icons_dir/Assets.car"
	cp "$work/iconcar/AppIcon.icns" "$icons_dir/icon.icns"
elif command -v iconutil >/dev/null; then
	echo "actool not found; macOS falls back to the flat icon.icns" >&2
	iconset="$work/icon.iconset"
	mkdir -p "$iconset"
	for size in 16 32 128 256 512; do
		magick "$master" -resize "${size}x${size}" "$iconset/icon_${size}x${size}.png"
		double=$((size * 2))
		magick "$master" -resize "${double}x${double}" "$iconset/icon_${size}x${size}@2x.png"
	done
	iconutil -c icns "$iconset" -o "$icons_dir/icon.icns"
else
	echo "actool and iconutil not found; keeping the checked-in icon.icns" >&2
fi

# 4. macOS menu bar template: the glyph's shape in black on transparency,
#    18 pt with a @2x copy, inside a 16x14 pt box so it keeps the margin
#    menu bar icons have. macOS colors it to match the menu bar.
magick "$work/glyph.png" -alpha extract -level 20%,70% -trim +repage "$work/tray-mask.png"
for scale in 1 2; do
	canvas=$((18 * scale))
	box="$((16 * scale))x$((14 * scale))"
	name="tray-template.png"
	[ "$scale" = 2 ] && name="tray-template@2x.png"
	magick "$work/tray-mask.png" -filter Lanczos -resize "$box" -background black \
		-gravity center -extent "${canvas}x${canvas}" "$work/tray-mask-$scale.png"
	magick -size "${canvas}x${canvas}" xc:black "$work/tray-mask-$scale.png" -alpha off \
		-compose CopyOpacity -composite -strip "PNG32:$icons_dir/$name"
done

# 5. Web assets. The favicon puts the glyph on a white rounded square so it
#    stays visible on dark tab bars. The Apple touch icon fills a white
#    square, because iOS rounds the corners itself and shows transparent
#    pixels as black. The logo keeps its transparency.
web="$root/apps/website/static"
magick "$work/glyph.png" -trim +repage -resize 770x770 "$work/glyph-tab.png"
magick -size 1024x1024 xc:none -fill white \
	-draw "roundrectangle 0,0,1023,1023,230,230" \
	"$work/glyph-tab.png" -gravity center -composite \
	-filter Lanczos -resize 48x48 -strip -depth 8 "$web/favicon.png"
magick "$work/glyph.png" -trim +repage -resize 640x640 "$work/glyph-touch.png"
magick -size 1024x1024 xc:white "$work/glyph-touch.png" -gravity center \
	-composite -alpha off -filter Lanczos -resize 180x180 -strip -depth 8 \
	"$web/apple-touch-icon.png"
magick "$master" -resize 256x256 "$web/logo.png"

echo "Assets regenerated from $source_png"
