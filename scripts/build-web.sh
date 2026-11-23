#!/bin/sh
# OxyBrush's browser build for Playground (patches/zbrush.yaml in the openplayground repository): the page in web/ is built with
# trunk into the folder given. Run from the repository's root: scripts/build-web.sh <dist>
set -eu
dist=$(realpath -m -- "$1")
cd "$(dirname "$0")/../web"
trunk build --release --locked --dist "$dist" --public-url ./
