#!/bin/bash
# Nástroje a cizí zdrojáky pro sestavení na Ubuntu 24.04 (jako správce).
S="$(cd "$(dirname "$0")" && pwd)"; set -e; export DEP=${DEP:-/home/claude/dep}; mkdir -p $DEP; cd $DEP
apt-get update; apt-get install -y rustc-1.97 cargo-1.97 rust-1.97-src gcc-mingw-w64-x86-64-posix g++-mingw-w64-x86-64-posix nasm meson ninja-build cmake qemu-user-static aapt apksigner zipalign dalvik-exchange libandroid-23-java android-sdk-platform-23 wine64 zip fonts-dejavu-core
pip install --break-system-packages ziglang==0.17.1 cargo-zigbuild
curl -sL https://github.com/strukturag/libheif/releases/download/v1.23.7/libheif-1.23.7.tar.gz | tar xz
curl -sL https://github.com/strukturag/libde265/releases/download/v1.1.3/libde265-1.1.3.tar.gz | tar xz
curl -sL https://codeload.github.com/videolan/dav1d/tar.gz/refs/tags/1.6.0 | tar xz
"$S/patch-rust-src.sh"; for T in win linux android; do T=$T "$S/build-native.sh"; done
