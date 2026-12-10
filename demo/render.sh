#!/usr/bin/env bash
# Re-renders demo.mp4, poster.png and the README hero (WebP / APNG / GIF) from src/index.html.
# Usage: ./demo/render.sh [FPS]      FPS = 24, 30 or 60 (default 60; also via FPS=60 env var)
# Requires: Node >= 22, FFmpeg (libx264, libwebp, apng, gif), Chrome for HyperFrames.
set -euo pipefail
FPS="${1:-${FPS:-60}}"
case "$FPS" in 24|30|60) ;; *) echo "error: FPS must be 24, 30 or 60 (got '$FPS')" >&2; exit 2;; esac
cd "$(dirname "$0")"
./fetch-gsap.sh   # third-party GSAP is fetched at build time, not stored in Git
(cd src && npx --yes hyperframes@0.9.93 lint && npx --yes hyperframes@0.9.93 render --output ../demo.mp4 --fps "$FPS" --quality standard)
ffmpeg -v error -y -ss 2.0 -i demo.mp4 -frames:v 1 poster.png
# Hero for the README: 960 px wide. GIF cannot do 60 fps (delay is in 1/100 s), so it is capped at 50 fps.
SCALE="scale=960:-1:flags=lanczos"
ffmpeg -v error -y -i demo.mp4 -vf "fps=$FPS,$SCALE" -loop 0 -c:v libwebp_anim -quality 70 -compression_level 6 -an demo.webp
# APNG: true-color 60 fps is ~48 MB, so it is quantized to a 128-colour palette (about 3 MB). Not linked from the README.
ffmpeg -v error -y -i demo.mp4 -vf "fps=$FPS,$SCALE,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" -plays 0 -pix_fmt pal8 -f apng demo.apng
ffmpeg -v error -y -i demo.mp4 -vf "fps=50,$SCALE,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" -loop 0 demo-50fps.gif
./verify.sh "$FPS"
