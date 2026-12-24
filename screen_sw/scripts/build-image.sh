#!/bin/sh
# Build the custom Cross Docker image used to compile for the Lyra Zero W.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
docker build -t lyra-zero-w-cross:local -f "$ROOT/docker/Dockerfile" "$ROOT/docker"
echo "built lyra-zero-w-cross:local"
