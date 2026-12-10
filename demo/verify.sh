#!/usr/bin/env bash
# Verifies the rendered demo assets without rendering. Usage: ./demo/verify.sh [FPS]  (default 60)
# Needs ffprobe and python3. Exits non-zero on the first failed check.
set -euo pipefail
FPS="${1:-60}"
cd "$(dirname "$0")"
fail() { echo "FAIL: $*" >&2; exit 1; }
V() { ffprobe -v error -select_streams v:0 "$@"; }

# MP4: size, exact frame rate, frame count (14 s) and no audio
[ "$(V -show_entries stream=width,height -of csv=p=0 demo.mp4)" = "1920,1080" ] || fail "demo.mp4 is not 1920x1080"
[ "$(V -show_entries stream=r_frame_rate -of csv=p=0 demo.mp4)" = "$FPS/1" ] || fail "demo.mp4 is not $FPS fps"
frames="$(V -count_frames -show_entries stream=nb_read_frames -of csv=p=0 demo.mp4)"
[ "$frames" = "$((FPS * 14))" ] || fail "demo.mp4 has $frames frames, expected $((FPS * 14))"
[ -z "$(ffprobe -v error -select_streams a -show_entries stream=index -of csv=p=0 demo.mp4)" ] || fail "demo.mp4 has audio"
echo "ok  demo.mp4  1920x1080  ${FPS} fps  $frames frames"

[ "$(ffprobe -v error -show_entries stream=width,height -of csv=p=0 poster.png)" = "1920,1080" ] || fail "poster.png is not 1920x1080"
echo "ok  poster.png  1920x1080"

# Animated images: real frame timing, parsed from the files (ffprobe averages are unreliable for WebP)
python3 - "$FPS" <<'PY'
import os, re, struct, sys
from collections import Counter
fps = int(sys.argv[1]); LIMIT = 10 * 1024 * 1024
def size(p):
    n = os.path.getsize(p); assert n < LIMIT, f"{p} is {n} bytes (limit {LIMIT})"; return n
def webp(p):
    d = open(p, 'rb').read(); i = 12; durs = []
    while i < len(d):
        t, n = d[i:i+4], struct.unpack('<I', d[i+4:i+8])[0]
        if t == b'ANMF': durs.append(int.from_bytes(d[i+20:i+23], 'little'))
        i += 8 + n + (n & 1)
    return durs
def apng(p):
    d = open(p, 'rb').read(); i = 8; durs = []
    while i < len(d):
        n, t = struct.unpack('>I4s', d[i:i+8])
        if t == b'fcTL':
            num, den = struct.unpack('>HH', d[i+8+20:i+8+24]); durs.append(1000 * num / (den or 100))
        i += 12 + n
    return durs
def gif(p):
    d = open(p, 'rb').read()
    return [struct.unpack('<H', d[m.start()+4:m.start()+6])[0] * 10 for m in re.finditer(b'\x21\xf9\x04', d)]
total = 14000
w = webp('demo.webp'); assert abs(sum(w) - total) <= 5, sum(w)
# WebP merges identical consecutive frames, so check the cadence of moving frames: 16/17 ms steps = 60 fps
step = [x for x in w if x in (16, 17)]; assert len(step) > 300 and abs(sum(step)/len(step) - 1000/fps) < 0.2, Counter(w).most_common(4)
print(f"ok  demo.webp  {size('demo.webp')/1e6:.2f} MB  {len(w)} frames, {sum(w)} ms, moving-frame step {sum(step)/len(step):.2f} ms = {1000*len(step)/sum(step):.1f} fps")
a = apng('demo.apng'); assert len(a) == fps * 14, len(a)
print(f"ok  demo.apng  {size('demo.apng')/1e6:.2f} MB  {len(a)} frames, {sum(a):.0f} ms, {1000*len(a)/sum(a):.1f} fps")
g = gif('demo-50fps.gif'); assert set(g) == {20} and len(g) == 700, Counter(g)
print(f"ok  demo-50fps.gif  {size('demo-50fps.gif')/1e6:.2f} MB  {len(g)} frames, all 20 ms = 50 fps (GIF max)")
PY
