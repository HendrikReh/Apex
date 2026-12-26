#!/bin/zsh
# Takes every picture and film on the project page from the game itself, into pages/assets.
# Runs the release build without a window. Takes about four minutes.
set -e
cd "$(dirname "$0")/.."
[[ $1 == --encode ]] || cargo build --release
export APEX_BIN=./target/release/apex
out=pages/assets
film() { # view, from-to in seconds, folder
  rm -rf shots/film
  APEX_VIEW=$1 APEX_FILM=$2 $APEX_BIN >/dev/null 2>&1
  rm -rf "shots/film-$3"; mv shots/film "shots/film-$3"
}
pic() { # picture in shots, name on the page, width, crop
  local crop=()
  [[ -n $4 ]] && crop=(-gravity center -crop $4 +repage)
  magick "shots/$1.png" $crop -resize "$3x" -quality 84 "$out/$2.webp"
}

if [[ $1 != --encode ]]; then
  tools/shoot.sh 4 planet planet:6 planet:1 planet:20 planet:24 star:0 dusk rocks station
  tools/shoot.sh 4 saltwing burr drayman lantern snare moth rampart shard
  tools/shoot.sh 4 station:42 station:1 station:3 station:33 station:7 station:2 cradle:7
  tools/shoot.sh 6 ui-title ui-market ui-chart ui-lesson ui-jobs
  tools/shoot.sh 15 ui-board:54
  tools/shoot.sh 4.5 ui-fight
  film ui-title 2,7 title
  film ui-tour 1.5,14 tour
  film ui-fight 1.8,8 fight
fi

for ship in saltwing burr drayman lantern snare moth rampart; do pic $ship-4 $ship 900 1230x820+0+0; done
pic shard-4 unknown 900 1230x820+0+0
pic planet-4 world-temperate 800; pic planet-6-4 world-desert 800; pic planet-1-4 world-ember 800; pic planet-20-4 world-giant 800
pic planet-24-4 world-ice 800; pic dusk-4 world-dusk 800; pic rocks-4 world-rocks 800; pic star-0-4 world-star 800
pic station-4 station-spindle 800; pic station-42-4 station-grist 800; pic station-1-4 station-trellis 800; pic station-3-4 station-bellows 800
pic station-33-4 station-carafe 800; pic station-7-4 station-orrery 800; pic station-2-4 station-leanto 800; pic cradle-7-4 station-lane 800
pic ui-market-6 market 1440; pic ui-chart-6 chart 1440; pic ui-lesson-6 lesson 1440; pic ui-fight-4.5 fight 1440
pic ui-jobs-6 jobs 1440; pic ui-board-54-15 boarding 1440

# The station, a fight, a jump. The last clip fades into the first, so the film can loop.
ffmpeg -y -v error -framerate 30 -start_number 0 -i shots/film-title/%05d.png -framerate 30 -start_number 24 -i shots/film-fight/%05d.png -framerate 30 -start_number 205 -i shots/film-tour/%05d.png -framerate 30 -start_number 105 -i shots/film-title/%05d.png -filter_complex "
  [0]trim=end_frame=105,setpts=PTS-STARTPTS[a];[1]trim=end_frame=110,setpts=PTS-STARTPTS[b];[2]trim=end_frame=150,setpts=PTS-STARTPTS[c];[3]trim=end_frame=15,setpts=PTS-STARTPTS[d];
  [a][b]xfade=duration=0.4:offset=3.1[ab];[ab][c]xfade=duration=0.4:offset=6.36[abc];[abc][d]xfade=duration=0.4:offset=10.9,scale=1280:-2:flags=lanczos,format=yuv420p" \
  -c:v libx264 -preset slow -crf 25 -movflags +faststart -an $out/flight.mp4
magick shots/film-title/00000.png -resize 1280x -quality 84 $out/flight.webp

# What a link to the page looks like when shared.
magick shots/station-4.png -resize 1200x -gravity center -crop 1200x630+0+0 +repage \
  \( -size 1200x630 'gradient:rgba(5,7,12,0)-rgba(5,7,12,0.9)' \) -composite \
  -gravity southwest -fill '#f2ecdf' -font '/System/Library/Fonts/Avenir Next Condensed.ttc' -pointsize 150 -annotate +56+84 'APEX' \
  -fill '#ffa63f' -font '/System/Library/Fonts/Avenir Next.ttc' -pointsize 32 -annotate +62+48 'Trade, fight and find your way through the Sallow Drift.' $out/social-preview.png
magick "$out/social-preview.png" -strip -define png:compression-level=9 "$out/social-preview.png"
ls -la $out | awk '{ print $5, $9 }'
