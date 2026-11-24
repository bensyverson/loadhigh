#!/bin/zsh
# Rebuilds examples/rogue/assets/ from the pixel text in art/.
# Run from anywhere: zsh examples/rogue/tools/art.sh
# GBCLI names the gbcli binary (default: gbcli on PATH).
set -e
here=${0:A:h:h}
gbcli=${GBCLI:-gbcli}
cd $here
mkdir -p build/art assets/tiles assets/sprites
python3 -I tools/ogre_tiles.py art/land.pixels build/art/land.pixels
$gbcli pixels build/art/land.pixels --png assets/tiles/land.png
$gbcli pixels art/hero.pixels --png assets/sprites/hero.png
$gbcli pixels art/foes.pixels --png assets/sprites/foes.png
