#!/usr/bin/env bash
set -eu
bin="$PWD/target/release/ReelFetch-terminal"
root=$(mktemp -d)
cp "$bin" "$root/ReelFetch-terminal"
bin="$root/ReelFetch-terminal"
cd "$root"
export XDG_CONFIG_HOME="$root/config"
mkdir site
ffmpeg -loglevel error -f lavfi -i color=c=blue:s=160x120:d=1 -f lavfi -i sine=d=1 -pix_fmt yuv420p -c:v libx264 -c:a aac site/demo.mp4
ffmpeg -loglevel error -i site/demo.mp4 -vn -c copy site/audio.m4a
ffmpeg -loglevel error -i site/demo.mp4 -an -c copy site/video.mp4
python3 - <<'PY' &
from http.server import SimpleHTTPRequestHandler,ThreadingHTTPServer
import os
os.chdir('site')
s=ThreadingHTTPServer(('127.0.0.1',0),SimpleHTTPRequestHandler)
open('../port','w').write(str(s.server_port))
s.serve_forever()
PY
server=$!
trap 'kill "$server"; rm -rf "$root"' EXIT
for i in {1..50}; do test -s port && break; sleep .1; done
base="http://127.0.0.1:$(cat port)"
url="$base/demo.mp4"
# Alternate left-only and right-only material from the existing fixture.
ffmpeg -v error -i site/audio.m4a -t 60 -af "aloop=loop=-1:size=44100,asetpts=N/SR/TB,pan=stereo|c0=c0|c1=c0,aeval=val(0)*lt(t\\,30)|val(1)*gte(t\\,30)" -c:a libmp3lame -b:a 192k site/pa.mp3
printf 'L\n%s/pa.mp3\nq\n' "$base" | "$bin" >/dev/null
pa="Downloads/pa - Mono 96kbps.mp3"
ffprobe -v error -show_streams -of json "$pa" | python3 -c '
import json,sys,os
a,=json.load(sys.stdin)["streams"]
assert (a["codec_name"],a["channels"],a["sample_rate"],a["bit_rate"])==("mp3",1,"44100","96000")
size=os.stat(sys.argv[1]).st_size
print("PA mono 60s bytes",size)
assert 720000<=size<725000' "$pa"
for t in 5 35;do
 ffmpeg -v error -ss "$t" -i "$pa" -t 1 -f s16le - | python3 -c 'import sys,array; assert max(array.array("h", sys.stdin.buffer.read()))>100'
done
"$bin" mp3-96 "$url" pa-video
test -s "pa-video/demo - Mono 96kbps.mp3"
printf "s\n6\n1\nq\n" | "$bin" >/dev/null
# Exercise the compatibility fallback with real 60 fps video and MP3 audio.
ffmpeg -v error -f lavfi -i testsrc2=size=320x240:rate=60:duration=1 -f lavfi -i sine=d=1 -c:v mpeg4 -c:a libmp3lame site/fast.mkv
"$bin" 120 "$base/fast.mkv" compat
ffprobe -v error -show_streams -of json "compat/fast - 120p.mp4" | python3 -c '
import json,sys
v,a=json.load(sys.stdin)["streams"]
assert (v["codec_name"],v["height"],v["pix_fmt"],v["avg_frame_rate"])==("h264",120,"yuv420p","30/1"),v
assert (a["codec_name"],a["profile"],a["channels"])==("aac","LC",2)'
printf "s\n6\n2\nq\n" | "$bin" >/dev/null
"$bin" best "$base/fast.mkv" original
cmp site/fast.mkv "original/fast - 240p.mkv"
printf "s\n6\n1\nq\n" | "$bin" >/dev/null
printf 'd\nmy files\n1\n%s\nq\n' "$url" | "$bin" >/dev/null
cmp site/demo.mp4 "my files/demo - 120p.mp4"
cp site/demo.mp4 site/REDRUM.mp4
"$bin" mp3-320 "$base/REDRUM.mp4" song
test -s "song/REDRUM - 320kbps.mp3"
cp site/demo.mp4 "site/Song [Live].mp4"
"$bin" best "$base/Song%20%5BLive%5D.mp4" brackets
cmp site/demo.mp4 "brackets/Song [Live] - 120p.mp4"
"$bin" formats "$url"
"$bin" best "$url" best
cmp site/demo.mp4 "best/demo - 120p.mp4"
"$bin" mp3 "$url" music
ffprobe -v error -show_entries stream=codec_name "music/demo - "*kbps.mp3 | grep mp3
cat >fixture <<END
#!/bin/sh
echo '{"id":"abc","title":"demo","formats":[{"url":"$base/audio.m4a","protocol":"http","acodec":"aac","vcodec":"none"},{"url":"$base/video.mp4","protocol":"http","height":120,"acodec":"none","vcodec":"mpeg4"},{"url":"$base/absent.mp4","protocol":"http","height":1080,"acodec":"none","vcodec":"mpeg4"}]}'
END
chmod +x fixture
printf "s\n6\n2\ns\n3\nq\n" | "$bin" >/dev/null
YT_DLP="$PWD/fixture" "$bin" 720 "$url" split
ffprobe -v error -show_entries stream=codec_type "split/demo - 120p.mkv" >streams
grep video streams
grep audio streams
# Check a second selection, cancellation and restarts from a different directory.
printf 'd\nFilms 影片\nq\n' | "$bin" > /dev/null
cd site
printf 'd\n\nq\n' | "$bin" > menu.log
grep -F "$root/Films 影片" menu.log
"$bin" best "$url" "$root/once"
cmp demo.mp4 "$root/once"/*.mp4
"$bin" best "$url"
cmp demo.mp4 "$root/Films 影片"/*.mp4
printf 'q\n' | "$bin" | grep -F "$root/Films 影片"
cd "$root"
printf 'd\nqueue\na\n7\n%s\n%s\n%s/audio.m4a\n\nq\n' "$url" "$url" "$base" | "$bin" > add.log
grep 'Already queued' add.log
grep 'QUEUE  2/2' add.log
test "$(find queue -name '*.mp3'|wc -l)" -eq 2
python3 -c 'import json; s=json.load(open("data/jobs.json")); assert "queue" not in s and len(s["history"])>=2'
for format in mp3-320 flac wav m4a opus; do
 "$bin" "$format" "$url" "$format"
 ffprobe -v error -show_entries stream=codec_name,bit_rate "$format"/*
done
