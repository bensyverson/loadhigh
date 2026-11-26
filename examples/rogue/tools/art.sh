#!/bin/zsh
# Rebuilds examples/rogue/assets/ from the pixel text in art/.
# Run from anywhere: zsh examples/rogue/tools/art.sh
# GBCLI names the gbcli binary (default: gbcli on PATH).
# The ogre's two poses (art/ogre_*.pixels) are `picture`s that ldh reads
# directly, so they need no PNG here.
set -e
here=${0:A:h:h}
gbcli=${GBCLI:-gbcli}
cd $here
mkdir -p assets/tiles assets/sprites
$gbcli pixels art/land.pixels --png assets/tiles/land.png
$gbcli pixels art/hero.pixels --png assets/sprites/hero.png
$gbcli pixels art/foes.pixels --png assets/sprites/foes.png
