#!/bin/bash
# Celý program:  T=win|linux|android scripts/build.sh   (nejdřív build-native.sh)
set -e; . "$(dirname "$0")/env.sh"; cd "$ROOT"
export PATH=/usr/lib/rust-1.97/bin:$PATH RUSTC_BOOTSTRAP=1
V=${ZV_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}
case $T in
 win)
  t=x86_64-pc-windows-gnu; W=$DEP/work/win
  export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$BIN/cc CC_x86_64_pc_windows_gnu=$BIN/cc AR_x86_64_pc_windows_gnu=$BIN/ar
  export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C target-feature=+crt-static -C target-cpu=x86-64-v2 -C link-arg=-static"
  res() { cat > $W/$1.rc <<X
1 ICON "$ROOT/assets/ikona.ico"
1 24 "$ROOT/assets/zeroview.manifest"
1 VERSIONINFO
FILEVERSION ${V//./,},0
PRODUCTVERSION ${V//./,},0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040504B0"
  BEGIN
   VALUE "ProductName", "ZeroView"
   VALUE "FileDescription", "$2"
   VALUE "CompanyName", "ZeroView"
   VALUE "OriginalFilename", "$1.exe"
   VALUE "FileVersion", "$V"
   VALUE "ProductVersion", "$V"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x405, 1200
 END
END
X
   $BIN/windres --codepage=65001 $W/$1.rc $W/$1.o; }
  if [ "$1" = setup ]; then
   res ZeroView-instalace "ZeroView – instalace"
   ZV_PAYLOAD=$2 ZV_RES=$W/ZeroView-instalace.o cargo build --release --target $t -Zbuild-std=std,panic_unwind --features setup --bin zvsetup
  else
   res ZeroView "ZeroView"
   ZV_RES=$W/ZeroView.o cargo build --release --target $t -Zbuild-std=std,panic_unwind --features desktop --bin zeroview
  fi;;
 linux)
  export RUSTFLAGS="-C target-cpu=x86-64-v2"
  cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.31 --features desktop --bin zeroview --bin zvdec;;
 android)
  t=aarch64-unknown-linux-musl; L=$OUT/lib
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=$BIN/c++ CC_aarch64_unknown_linux_musl=$BIN/cc AR_aarch64_unknown_linux_musl=$BIN/ar
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-feature=+crt-static -C link-self-contained=no -C link-arg=-Wl,-z,max-page-size=65536"
  ZV_LINK="$OUT/zvheif.o $L/libheif.a $L/libde265.a $L/libdav1d.a" cargo build --release --target $t -Zbuild-std=std,panic_unwind --features heif-static --bin zvdec;;
esac
