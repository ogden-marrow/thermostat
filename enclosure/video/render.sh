#!/usr/bin/env bash
# Renders site/media/hype.mp4 from enclosure/video/scene.scad (OpenSCAD preview frames + ffmpeg). ~10 min on 12 cores.
set -euo pipefail
cd "$(dirname "$0")"; W=$(mktemp -d); F=$W/frames; mkdir -p "$F"
python3 shots.py > "$W/jobs.txt"
xargs -P "$(nproc)" -L 1 sh -c 'openscad -o '"$F"'/$0_$(printf %04d $1).png -D "part=\"none\"" -D t=$2 -D temp=$3 -D lit=$4 -D "col=\"$5\"" -D "finish=\"$6\"" -D "wallc=\"$7\"" --preview --imgsize=1920,1080 --colorscheme=Tomorrow --camera=$8 --projection=p scene.scad >/dev/null 2>&1' < "$W/jobs.txt"
FN=$(fc-match -f '%{file}' 'DejaVu Sans')
cap() { echo "drawtext=fontfile=$FN:text='$1':fontcolor=white:fontsize=56:box=1:boxcolor=black@0.5:boxborderw=22:x=(w-text_w)/2:y=h-160:alpha='if(lt(t,0.4),t/0.4,if(gt(t,$2-0.4),($2-t)/0.4,1))'"; }
mk() { ffmpeg -loglevel error -y -framerate 30 -i "$F/$1_%04d.png" -vf "$(cap "$2" "$3"),format=yuv420p" -c:v libx264 -crf 20 "$W/seg_$1.mp4"; }
mk a "Meet the thermostat you build yourself." 2.5
mk b "Screws to any wall. Board drops in. Shell snaps on." 4
mk c "No screen. Just the number." 3
mk d "Pick your colour." 4
mk e "Or go premium\: milled aluminium. Walnut." 3
mk f "Matter. Home Assistant. All Rust." 2
ffmpeg -loglevel error -y -f lavfi -i color=c=0x111112:s=1920x1080:d=3:r=30 -vf "drawtext=fontfile=$FN:text='Open hardware. Open source.':fontcolor=white:fontsize=72:x=(w-text_w)/2:y=h/2-90:alpha='min(1,t/0.6)',drawtext=fontfile=$FN:text='github.com/ogden-marrow/thermostat':fontcolor=0xff6a33:fontsize=44:x=(w-text_w)/2:y=h/2+20:alpha='min(1,max(0,(t-0.5)/0.6))',format=yuv420p" -c:v libx264 -crf 20 "$W/seg_z.mp4"
printf "file '$W/seg_%s.mp4'\n" a b c d e f z > "$W/list.txt"
ffmpeg -loglevel error -y -f concat -safe 0 -i "$W/list.txt" -c:v libx264 -crf 24 -preset slow -movflags +faststart -pix_fmt yuv420p ../../site/media/hype.mp4
rm -rf "$W"
