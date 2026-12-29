#!/bin/bash
# HEIC + AVIF knihovna:  T=win|linux|android scripts/build-native.sh
set -e; . "$(dirname "$0")/env.sh"
W=$DEP/work/$T; mkdir -p $W
CF="-O3 -g0 -ffunction-sections -fdata-sections -fPIC"; [ $T = win ] && CF="-O3 -g0 -ffunction-sections -fdata-sections"
cat > $W/cross.ini <<X
[binaries]
c='$BIN/cc'
cpp='$BIN/c++'
ar='$BIN/ar'
strip='true'
nasm='/usr/bin/nasm'
$( [ $T = win ] && echo "windres='$BIN/windres'")
[host_machine]
system='$MSYS'
cpu_family='$CPU'
cpu='$CPU'
endian='little'
X
export PKG_CONFIG_LIBDIR=$OUT/lib/pkgconfig
[ -f $OUT/lib/libdav1d.a ] || { meson setup --wipe $W/dav1d $DEP/dav1d-1.6.0 --cross-file $W/cross.ini --prefix $OUT --libdir lib --default-library static --buildtype release -Denable_tools=false -Denable_tests=false >$W/dav1d.log || meson setup $W/dav1d $DEP/dav1d-1.6.0 --cross-file $W/cross.ini --prefix $OUT --libdir lib --default-library static --buildtype release -Denable_tools=false -Denable_tests=false; ninja -C $W/dav1d install | tail -2; }
C="-G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_SYSTEM_NAME=$SYS -DCMAKE_SYSTEM_PROCESSOR=$CPU -DCMAKE_C_COMPILER=$BIN/cc -DCMAKE_CXX_COMPILER=$BIN/c++ -DCMAKE_AR=$BIN/ar -DCMAKE_RANLIB=$BIN/ranlib -DCMAKE_INSTALL_PREFIX=$OUT -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_PREFIX_PATH=$OUT -DCMAKE_FIND_ROOT_PATH=$OUT -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY -DBUILD_SHARED_LIBS=OFF"
[ $T = win ] && C="$C -DCMAKE_RC_COMPILER=$BIN/windres"
[ -f $OUT/lib/libde265.a ] || { cmake -S $DEP/libde265-1.1.3 -B $W/de265 $C -DCMAKE_C_FLAGS="$CF" -DCMAKE_CXX_FLAGS="$CF" -DENABLE_SDL=OFF -DENABLE_ENCODER=OFF >$W/de.log; ninja -C $W/de265 install | tail -2; }
[ -f $OUT/lib/libheif.a ] || { cmake -S $DEP/libheif-1.23.7 -B $W/heif $C -DCMAKE_C_FLAGS="$CF -DLIBDE265_STATIC_BUILD" -DCMAKE_CXX_FLAGS="$CF -DLIBDE265_STATIC_BUILD" -DENABLE_PLUGIN_LOADING=OFF -DWITH_LIBDE265=ON -DWITH_DAV1D=ON -DWITH_DAV1D_PLUGIN=OFF \
  -DWITH_X265=OFF -DWITH_X264=OFF -DWITH_AOM_DECODER=OFF -DWITH_AOM_ENCODER=OFF -DWITH_OpenH264_DECODER=OFF -DWITH_OpenJPEG_DECODER=OFF -DWITH_OpenJPEG_ENCODER=OFF -DWITH_LIBSHARPYUV=OFF -DWITH_EXAMPLES=OFF -DWITH_GDK_PIXBUF=OFF -DBUILD_TESTING=OFF -DBUILD_DOCUMENTATION=OFF >$W/heif.log 2>&1; grep -iE 'compiling .(libde265|dav1d)' $W/heif.log || true; ninja -C $W/heif install | tail -2; }
L="$OUT/lib/libheif.a $OUT/lib/libde265.a $OUT/lib/libdav1d.a"; I="-I$OUT/include -DLIBHEIF_STATIC_BUILD -std=c++20"
case $T in
 win) $BIN/c++ $CF $I -shared -static -s -Wl,--gc-sections $ROOT/native/zvheif.cc $L -o $OUT/zvheif.dll;;
 linux) echo "{global: zv_heif_*; local: *;};" > $W/v.map; $BIN/c++ $CF $I -shared -s -Wl,--gc-sections -Wl,--version-script=$W/v.map $ROOT/native/zvheif.cc $L -lpthread -lm -o $OUT/libzvheif.so;;
 android) $BIN/c++ $CF $I -c $ROOT/native/zvheif.cc -o $OUT/zvheif.o;;
esac
ls -la $OUT/*zvheif*
