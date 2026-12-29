# společné cesty; T = win | linux | android
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd); DEP=${DEP:-/home/claude/dep}; OUT=$DEP/out/$T; BIN=$DEP/bin/$T
mkdir -p "$BIN" "$OUT"
case $T in
 win) TRIPLE=x86_64-w64-mingw32; CPU=x86_64; SYS=Windows; MSYS=windows
   for a in gcc:gcc-posix g++:g++-posix ar:ar ranlib:ranlib windres:windres; do ln -sf /usr/bin/$TRIPLE-${a#*:} "$BIN/${a%%:*}"; done; ln -sf gcc "$BIN/cc"; ln -sf g++ "$BIN/c++";;
 linux) ZT=x86_64-linux-gnu.2.31; CPU=x86_64; SYS=Linux; MSYS=linux;;
 android) ZT=aarch64-linux-musl; CPU=aarch64; SYS=Linux; MSYS=linux;;
esac
if [ $T != win ]; then
 for c in cc c++; do cat > "$BIN/$c" <<X
#!/bin/sh
# zig se hlásí jako ld64/zig, meson zná jen lld; u výpisu maker neumí příponu verze glibc
t=$ZT
for a in "\$@"; do case "\$a" in -Wl,--version) echo "LLD 19.0.0 (compatible with GNU linkers)"; exit 0;; -dM) t=${ZT%%.*};; esac; done
exec python3 -m ziglang $c -target \$t "\$@"
X
 done
 for c in ar ranlib; do printf '#!/bin/sh\nexec python3 -m ziglang %s "$@"\n' $c > "$BIN/$c"; done; chmod +x "$BIN"/*
fi
