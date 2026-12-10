#!/bin/sh
# Turns play's cursor drawings (*.svg) into the 32 px PNGs it shows, and a dimmed grey copy of each
# for things out of reach (*-far.png). Run it after changing a drawing.
set -e
cd "$(dirname "$0")"
for svg in *.svg; do
  name="${svg%.svg}"
  rsvg-convert -w 32 -h 32 "$svg" -o "$name.png"
  magick "$name.png" -colorspace Gray -channel A -evaluate multiply 0.7 +channel -strip "$name-far.png"
  magick "$name.png" -strip "$name.png"
done
