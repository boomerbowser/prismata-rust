#!/bin/bash
# Makes patched/: vello_gpu's shader crate with no texture passed as an argument (unargue.py). patch.sh COMPILED_SHADERS_RS
cd "$(dirname "$0")"; rm -rf patched; mkdir patched; cp -R ~/.cargo/registry/src/*/vello_gpu_shaders-0.4.0 patched/vello_gpu_shaders; chmod -R u+w patched
python3 unargue.py "$1" patched/vello_gpu_shaders/src/unargued.rs
sed -i '' 's|include!(concat!(env!("OUT_DIR"), "/compiled_shaders.rs"));|include!("unargued.rs");|' patched/vello_gpu_shaders/src/lib.rs
