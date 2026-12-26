#!/usr/bin/env bash
# Regenerates the HEIC fixtures in this folder (needs ImageMagick, exiv2, heif-enc, python3).
#
# Every fixture stores the same 64x48 picture: blue, with a red top-left quadrant.
# Shown the right way up, each must be:
#   upright-64x48.heic          64x48, red top-left (no orientation at all)
#   irot-90cw-64x48.heic        48x64, red top-right (HEIF `irot` rotation, as phones write it)
#   exif6-64x48.heic            48x64, red top-right (EXIF Orientation 6 only, no `irot`)
#   irot-and-exif6-64x48.heic   48x64, red top-right (`irot` plus a stale EXIF Orientation 6,
#                               as iPhones write it: rotating twice would put red bottom-right)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

magick -size 64x48 xc:blue -fill red -draw "rectangle 0,0 31,23" base.png
magick base.png -quality 95 base.jpg
exiv2 -M"set Exif.Image.Orientation Short 1" base.jpg
cp base.jpg base6.jpg
exiv2 -M"set Exif.Image.Orientation Short 6" base6.jpg

heif-enc -q 90 -o "$here/upright-64x48.heic" base.png
heif-enc -q 90 --rotate-cw 90 -o "$here/irot-90cw-64x48.heic" base.png
# heif-enc keeps an EXIF block with Orientation 1 and stores no rotation.
heif-enc -q 90 -o exif1.heic base.jpg
# heif-enc turns EXIF Orientation 6 into an `irot` and resets the EXIF tag to 1.
heif-enc -q 90 -o irot-exif1.heic base6.jpg

# Sets the (single) EXIF Orientation tag inside a HEIC file to 6, in place.
set_exif_orientation_6() {
    python3 -I - "$1" "$2" <<'PY'
import struct, sys
data = bytearray(open(sys.argv[1], "rb").read())
for magic, end in ((b"II*\x00", "<"), (b"MM\x00*", ">")):
    tiff = data.find(magic)
    if tiff >= 0:
        break
else:
    sys.exit("no TIFF header")
ifd = tiff + struct.unpack_from(end + "I", data, tiff + 4)[0]
(count,) = struct.unpack_from(end + "H", data, ifd)
for i in range(count):
    entry = ifd + 2 + 12 * i
    if struct.unpack_from(end + "H", data, entry)[0] == 0x0112:
        struct.pack_into(end + "H", data, entry + 8, 6)
        open(sys.argv[2], "wb").write(data)
        break
else:
    sys.exit("no Orientation tag")
PY
}
set_exif_orientation_6 exif1.heic "$here/exif6-64x48.heic"
set_exif_orientation_6 irot-exif1.heic "$here/irot-and-exif6-64x48.heic"

for f in upright-64x48 irot-90cw-64x48 exif6-64x48 irot-and-exif6-64x48; do
    echo "== $f.heic"
    heif-info "$here/$f.heic" | grep -E "^image:|angle|Exif"
done
