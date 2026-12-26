#!/usr/bin/env bash
# Regenerate every picture of the Noura mark from the brand source.
#
# The brand source is the N glyph on a flat background. This script cuts the
# glyph out, checks the result, and builds:
#
#   * a layered `AppIcon.icon` for macOS 26 and later, compiled to `Assets.car`
#     with `actool`, so the system draws the squircle, background, and
#     light/dark/tinted appearances
#   * full-bleed PNG and Windows icons for the desktop packages, in
#     apps/desktop/icons, the drag icon, the menu bar template, and the
#     Linux icon on its dark plate
#   * the mark in the app's welcome dialog
#   * the Windows Store tiles, through generate-windows-tiles.sh
#   * favicons, apple-touch-icon, and logo for the website, and the logo on
#     the blog covers
#   * the traced SVG mark in the ChatGPT sign-in page and the sync server's
#     templates
#
# The blog covers need a browser and the website's packages, so they stay a
# separate step: `bun apps/website/scripts/covers/generate.ts`.
#
# `generate-icons.sh --check <png>` only checks a cut-out glyph for holes and
# notches.
#
# Requires ImageMagick, potrace and Python 3, and the Apple toolchain
# (`actool`) for the macOS icon. Without `actool`, macOS falls back to a flat
# icon.icns built with `iconutil`, or keeps the checked-in one.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
source_png="$root/assets/brand/noura-logo.png"
icons_dir="$root/apps/desktop/icons"
app_icon="$root/assets/macos/AppIcon.icon"
source_background='#FDFAFD'

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# areas <black and white picture> <connectivity> <smallest area>: how many
# separate white areas it has.
areas() {
	magick "$1" -define connected-components:verbose=true \
		-define connected-components:exclude-header=true \
		-connected-components "$2" null: |
		awk -v least="$3" '$NF ~ /255|white/ && $4 >= least { n++ } END { print n + 0 }'
}

# check_glyph <png>: fail if the glyph has a hole, a notch or a loose piece.
# The N is open, so all of its background is one area. Its outline is round
# everywhere, so smoothing it changes nothing, except where the stem meets
# the arch: closing fills that one corner.
check_glyph() {
	local holes notches spurs
	magick "$1" -alpha extract -threshold 50% -bordercolor black -border 20 \
		"$work/shape.png"
	magick "$work/shape.png" -negate "$work/around.png"
	magick "$work/shape.png" -morphology Close Disk:8 "$work/shape.png" \
		-compose Difference -composite -threshold 50% "$work/notches.png"
	magick "$work/shape.png" -morphology Open Disk:8 "$work/shape.png" \
		-compose Difference -composite -threshold 50% "$work/spurs.png"
	holes=$(($(areas "$work/around.png" 4 1) - 1))
	notches=$(($(areas "$work/notches.png" 8 5) - 1))
	spurs="$(areas "$work/spurs.png" 8 5)"
	if [ "$holes" -ne 0 ] || [ "$notches" -ne 0 ] || [ "$spurs" -ne 0 ]; then
		echo "error: the cut-out glyph is damaged: $holes holes, $notches notches, $spurs spurs in $1" >&2
		return 1
	fi
}

if [ "${1:-}" = --check ]; then
	check_glyph "${2:?usage: generate-icons.sh --check <png>}"
	exit
fi

for tool in magick potrace python3; do
	if ! command -v "$tool" >/dev/null; then
		echo "error: $tool is missing. Install it with: brew install imagemagick potrace" >&2
		exit 1
	fi
done
if [ ! -f "$source_png" ]; then
	echo "missing brand source: $source_png" >&2
	exit 1
fi

# Every PNG leaves out the time it was made, so an unchanged picture stays the
# same file.
magick() {
	command magick -define png:exclude-chunks=date,time "$@"
}

# ico <icon> <png>...: pack PNGs into a Windows icon in this order.
# ImageMagick would store the small ones with a palette.
ico() {
	python3 -I - "$@" <<'PYTHON'
import struct
import sys

pictures = [open(path, "rb").read() for path in sys.argv[2:]]
offset = 6 + 16 * len(pictures)
header = struct.pack("<3H", 0, 1, len(pictures))
for picture in pictures:
    width, height = struct.unpack(">2I", picture[16:24])
    header += struct.pack("<4B2H2I", width % 256, height % 256, 0, 0, 1, 32, len(picture), offset)
    offset += len(picture)
with open(sys.argv[1], "wb") as icon:
    icon.write(header + b"".join(pictures))
PYTHON
}

# 1. Cut the glyph out of its flat background. The tip of the tail is almost
#    as light as the paper, so a color key eats into it. Instead:
#
#    a. Flood the paper from the corner. What the flood can't reach is the
#       glyph, so it has no holes.
#    b. Take the glyph's colors from just inside its edge and the paper's from
#       just outside, and spread both across the edge. Where the stem meets
#       the arch, a few pixels of paper show through: `speck` gives them the
#       colors around them.
#    c. An edge pixel's opacity is how far its color lies from the paper's
#       toward the glyph's. It takes the glyph's color, so no light fringe
#       shows on a dark background.
magick "$source_png" -bordercolor "$source_background" -border 1 \
	-fuzz 4% -fill black -draw 'color 0,0 floodfill' \
	+fuzz -fill white +opaque black -shave 1x1 -colorspace gray "$work/mask.png"
magick "$source_png" -fuzz 5% -fill black +opaque "$source_background" \
	-fill white +opaque black -colorspace gray "$work/mask.png" \
	-compose Multiply -composite -morphology Dilate Disk:5 "$work/speck.png"
magick "$work/mask.png" -morphology Erode Disk:1.5 "$work/inside.png"
magick "$work/inside.png" \( "$work/speck.png" -negate \) \
	-compose Multiply -composite "$work/glyph-seed.png"
magick "$work/mask.png" -morphology Dilate Disk:1.5 -negate "$work/paper-seed.png"
for part in glyph paper; do
	magick "$source_png" "$work/$part-seed.png" -alpha off \
		-compose CopyOpacity -composite \
		\( -clone 0 -channel RGBA -blur 0x1 -channel A -evaluate multiply 100000 -clamp +channel \) \
		\( -clone 0 -channel RGBA -blur 0x4 -channel A -evaluate multiply 100000 -clamp +channel \) \
		-reverse -background none -compose Over -flatten -alpha off "$work/$part-color.png"
done
magick "$source_png" "$work/glyph-color.png" "$work/paper-color.png" -channel R -fx '
	((u.r-u[2].r)*(u[1].r-u[2].r) + (u.g-u[2].g)*(u[1].g-u[2].g) + (u.b-u[2].b)*(u[1].b-u[2].b)) /
	max(0.0001, (u[1].r-u[2].r)^2 + (u[1].g-u[2].g)^2 + (u[1].b-u[2].b)^2)' \
	-separate -clamp -level 5%,95% "$work/edge.png"
magick "$work/edge.png" "$work/inside.png" -compose Lighten -composite \
	\( "$work/paper-seed.png" -negate \) -compose Darken -composite "$work/opacity.png"
magick "$work/glyph-color.png" "$work/opacity.png" -alpha off \
	-compose CopyOpacity -composite "$work/glyph.png"
check_glyph "$work/glyph.png"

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
cp "$icons_dir/64x64.png" "$root/apps/desktop/assets/drag-icon.png"
# 32 pixels come first, because some readers only take an icon's first picture.
frames=()
for size in 32 16 24 48 64 256; do
	magick "$master" -resize "${size}x${size}" "PNG32:$work/ico-$size.png"
	frames+=("$work/ico-$size.png")
done
ico "$icons_dir/icon.ico" "${frames[@]}"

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

# 5. The Linux icon: the glyph on its dark plate.
magick "$work/glyph.png" -trim +repage -resize 284x284 "$work/glyph-linux.png"
magick "$root/assets/brand/linux-icon-plate.png" "$work/glyph-linux.png" \
	-gravity center -composite -strip \
	"PNG32:$root/apps/desktop/packaging/linux/app.noura.Noura.png"

# 6. The mark in the welcome dialog fills its picture's width.
magick "$work/glyph.png" -trim +repage -resize 288x288 -background none \
	-gravity center -extent 288x288 -strip \
	"PNG32:$root/crates/app-ui/assets/brand/noura-mark.png"

# 7. Web assets. The favicon puts the glyph on a white rounded square so it
#    stays visible on dark tab bars. The Apple touch icon fills a white
#    square, because iOS rounds the corners itself and shows transparent
#    pixels as black. The logo keeps its transparency.
web="$root/apps/website/static"
magick "$work/glyph.png" -trim +repage -resize 770x770 "$work/glyph-tab.png"
magick -size 1024x1024 xc:none -fill white \
	-draw "roundrectangle 0,0,1023,1023,230,230" \
	"$work/glyph-tab.png" -gravity center -composite \
	-filter Lanczos -resize 48x48 -strip -depth 8 "$web/favicon.png"
ico "$web/favicon.ico" "$web/favicon.png"
magick "$work/glyph.png" -trim +repage -resize 640x640 "$work/glyph-touch.png"
magick -size 1024x1024 xc:white "$work/glyph-touch.png" -gravity center \
	-composite -alpha off -filter Lanczos -resize 180x180 -strip -depth 8 \
	"$web/apple-touch-icon.png"
magick "$master" -resize 256x256 "$web/logo.png"
cp "$master" "$root/apps/website/scripts/covers/logos/noura.png"

# 8. The traced mark, in 1/10 of a pixel of a 256-pixel picture. The gradient
#    beside each path stays as it is.
magick "$master" -alpha extract -threshold 50% -negate "$work/mark.pbm"
potrace -s -u 2.5 -a 1.3 -O 1 "$work/mark.pbm" -o "$work/mark.svg"
mark="$(tr '\n' ' ' < "$work/mark.svg" | sed -E 's/.* d="([^"]*)".*/\1/')"
templates="$root/crates/sync-server/templates"
MARK="$mark" perl -0pi -e \
	's/(scale\(\.1 -\.1\)" d=")[^"]*"/$1$ENV{MARK}"/g or die "no mark in $ARGV\n"' \
	"$templates/account.html" "$templates/base.html"
# The same path as a Rust string, folded with a backslash at each line's end.
folded="$(printf 'd=\\"%s' "$mark" | fold -s -w 84 | sed '$!s/$/\\/')"
MARK="$folded" perl -0pi -e \
	's/(scale\(\.1 -\.1\)\\" )(?:\\\n)?d=\\".*?(?=\\"\/>)/$1\\\n$ENV{MARK}/s or die "no mark in $ARGV\n"' \
	"$root/crates/local-core/src/ai/chatgpt_page.rs"

# 9. The Windows Store tiles.
"$root/scripts/generate-windows-tiles.sh"

echo "Assets regenerated from $source_png"
