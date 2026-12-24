#!/bin/bash
# Gets the pictures of wood and bark (CC0, polyhaven.com) that kit.py lays on beams and boards into tex/.
cd "$(dirname "$0")" && mkdir -p tex && cd tex || exit 1
for t in rough_wood oak_veneer_01 white_oak_veneer pine_bark wood_peeling_paint_weathered; do
  for k in diff disp; do
    f=${t}_${k}_2k.jpg
    [ -s "$f" ] || curl -fsSLo "$f" "https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/$t/$f" || exit 1
  done
done
