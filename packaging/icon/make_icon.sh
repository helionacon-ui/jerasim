#!/usr/bin/env bash
# Renders assets/icon-1024.png from packaging/icon/icon.svg: the personal mark, the rune Jera
# on a microchip drawn in 3D, the same one the study guides («Apuntes») use. Needs rsvg-convert.
# Run from the repository root: packaging/icon/make_icon.sh
set -euo pipefail
rsvg-convert -w 1024 -h 1024 packaging/icon/icon.svg -o assets/icon-1024.png
echo assets/icon-1024.png
