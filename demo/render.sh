#!/usr/bin/env bash
# Re-renders demo.mp4, poster.png and demo.webp from src/index.html.
# Requires: Node >= 22, FFmpeg (libx264, libwebp), Chrome for HyperFrames.
set -euo pipefail
cd "$(dirname "$0")"
./fetch-gsap.sh   # third-party GSAP is fetched at build time, not stored in Git
(cd src && npx --yes hyperframes@0.9.93 lint && npx --yes hyperframes@0.9.93 render --output ../demo.mp4 --fps 30 --quality standard)
ffmpeg -v error -y -ss 2.0 -i demo.mp4 -frames:v 1 poster.png
ffmpeg -v error -y -i demo.mp4 -vf "fps=12,scale=720:-1:flags=lanczos" -loop 0 -c:v libwebp_anim -quality 60 -compression_level 6 -an demo.webp
ffprobe -v error -show_entries stream=codec_name,width,height,r_frame_rate,nb_frames,duration -of default=nw=1 demo.mp4
