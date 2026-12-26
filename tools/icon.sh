#!/bin/zsh
# Draws tools/icon.png from a picture of the game and the mark on the project page.
# Needs shots/dusk-4.png, see tools/shoot.sh.
set -e
cd "$(dirname "$0")/.."
t=$(mktemp -d)
sed -e '/<rect/d' pages/assets/logo.svg > $t/mark.svg
magick shots/dusk-4.png -crop 1080x1080+300+0 +repage -resize 824x824 -modulate 118,115 $t/sky.png
magick -background none -density 900 $t/mark.svg -resize 660x660 $t/mark.png
magick $t/mark.png -background black -shadow 70x14+0+8 $t/shadow.png
magick -size 824x824 xc:none -fill white -draw 'roundrectangle 0,0 823,823 185,185' $t/mask.png
magick $t/sky.png \( $t/shadow.png \) -gravity center -geometry +0+10 -composite $t/mark.png -gravity center -composite $t/mask.png -alpha off -compose CopyOpacity -composite $t/tile.png
magick -size 1024x1024 xc:none $t/tile.png -gravity center -compose over -composite -strip tools/icon.png
magick $t/sky.png $t/mark.png -gravity center -composite -resize 180x180 -strip pages/assets/apple-touch-icon.png
