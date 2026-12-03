#!/bin/sh
# The television class, done properly. On Mesa, wgpu's GL backend prefers a
# desktop OpenGL context whenever EGL offers one (wgpu-hal 30, gles/egl.rs),
# so MESA_GLES_VERSION_OVERRIDE alone changes nothing: run.sh's "es30" rows
# ran on OpenGL 4.5 with compute shaders. Here llvmpipe reports OpenGL 3.3
# and drops GL_ARB_compute_shader, which is the test wgpu uses for
# DownlevelFlags::COMPUTE_SHADERS (gles/adapter.rs). Run after run.sh, from
# the repository root, the same way.
set -eu
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends libfontconfig1 libfreetype6 mesa-vulkan-drivers libvulkan1 libegl1 libegl-mesa0 \
  libgles2 libgl1-mesa-dri >/dev/null
B=/work/target/s05/linux-target/release/s05-run
OUT=target/s05/out-linux.nocompute
rm -rf $OUT; mkdir -p $OUT
export EGL_PLATFORM=surfaceless MESA_GL_VERSION_OVERRIDE=3.3 MESA_GLSL_VERSION_OVERRIDE=330 \
  MESA_EXTENSION_OVERRIDE=-GL_ARB_compute_shader
for task in smoke blend calibrate glyphs frame; do
  for c in vello gpu; do $B $task $c gl $OUT || true; done
done
echo finished
