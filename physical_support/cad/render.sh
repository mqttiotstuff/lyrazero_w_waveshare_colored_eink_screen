#!/bin/sh
# Export the parts and the pictures from eink_frame.scad.
#   ./render.sh parts    STL and DXF in out/
#   ./render.sh images   3D views in ../images/
# The dimensioned drawings are made by drawings.py.
set -e
cd "$(dirname "$0")"
part() { openscad -q -D "view=\"$1\"" -o "out/$2" eink_frame.scad; }
image() { openscad -q -D "view=\"$1\"" --imgsize=1400,1000 --colorscheme=Tomorrow --projection=p --camera="$2" -o "../images/$1.png" eink_frame.scad; }
case "$1" in
parts)
    mkdir -p out
    for p in carrier carrier_rim cover spacer cradle_side; do part $p $p.stl; done
    for p in wood_ring wood_back cradle; do part ${p}_2d $p.dxf; done
    ;;
images)
    image simple_exploded 0,0,10,62,0,32,840
    image simple 0,0,10,28,0,14,520
    image exploded 0,0,48,62,0,32,960
    image open 0,0,10,28,0,14,520
    image wall 0,0,10,40,0,24,560
    image desk 0,-45,70,72,0,140,640
    image wood 0,0,30,52,0,28,620
    ;;
*) sed -n '2,5p' "$0"; exit 1 ;;
esac
