#!/bin/sh
# S-05's E2 runs in a Linux container (Debian trixie, Mesa's lavapipe and
# llvmpipe), started from the repository root by:
#
#   docker run --rm -v "$PWD:/work" -v s05-cargo:/cargo -w /work debian:trixie-slim sh spikes/S-05/container/run.sh
#
# It builds the runner for Linux, then runs every task for every candidate
# on Vulkan (lavapipe), OpenGL ES 3.2 (llvmpipe) and OpenGL ES 3.0 (llvmpipe
# told to report 3.0, so no compute shaders: the television class).
set -eu
export DEBIAN_FRONTEND=noninteractive CARGO_HOME=/cargo RUSTUP_HOME=/cargo/rustup
apt-get update -qq
apt-get install -y -qq --no-install-recommends ca-certificates curl build-essential pkg-config \
  python3 libfontconfig1-dev libfreetype-dev mesa-vulkan-drivers libvulkan1 libegl1 libegl-mesa0 \
  libgles2 libgl1-mesa-dri >/dev/null
[ -x /cargo/bin/rustup ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --default-toolchain none >/dev/null
export PATH=/cargo/bin:$PATH
cd spikes/S-05
export CARGO_TARGET_DIR=/work/target/s05/linux-target
cargo build --release -p s05-run 2>&1 | tail -3
cargo build --profile size -p s05-empty -p s05-base -p s05-vello -p s05-gpu -p s05-cpu -p s05-skia 2>&1 | tail -3
cd /work
B=$CARGO_TARGET_DIR/release/s05-run
OUT=target/s05/out-linux
rm -rf $OUT; mkdir -p $OUT
for c in empty base vello gpu cpu skia; do
  echo "size	$c	$(stat -c %s $CARGO_TARGET_DIR/size/s05-$c)" >> $OUT/sizes.tsv
done
dpkg-query -W mesa-vulkan-drivers libegl-mesa0 > $OUT/mesa.txt
export EGL_PLATFORM=surfaceless
for task in smoke blend calibrate glyphs frame; do
  for c in vello gpu; do
    $B $task $c vulkan $OUT || true
    $B $task $c gl $OUT || true
    MESA_GLES_VERSION_OVERRIDE=3.0 $B $task $c gl $OUT.es30 || true
  done
  for c in cpu skia; do $B $task $c none $OUT || true; done
  [ $task = frame ] && { $B frame cpu-mt none $OUT || true; }
done
cat $OUT.es30/results.tsv >> $OUT/results-es30.tsv 2>/dev/null || true
echo finished
