#!/bin/sh
# Kääntää x264:n staattiseksi kirjastoksi arm64-v8a-puhelimille, issue 24 häviötön kojelautakamera.
# Gradle ajaa tämän ennen CMakea. Lähde on kiinnitetty committiin, jotta käännös toistuu samana.
# x264 on GPL versio 2 tai myöhempi (x264.c), sovellus AGPL-3.0.
set -eu
NDK="$1"
OUT="$2"
COMMIT=0480cb05fa188d37ae87e8f4fd8f1aea3711f7ee
[ -f "$OUT/lib/libx264.a" ] && [ "$(cat "$OUT/commit" 2>/dev/null)" = "$COMMIT" ] && exit 0
SRC="$OUT/src"
rm -rf "$OUT"
mkdir -p "$SRC"
git -C "$SRC" init -q
git -C "$SRC" fetch -q --depth 1 https://code.videolan.org/videolan/x264.git "$COMMIT"
git -C "$SRC" checkout -q FETCH_HEAD
case "$(uname -s)" in Darwin) HOST=darwin-x86_64 ;; *) HOST=linux-x86_64 ;; esac
TC="$NDK/toolchains/llvm/prebuilt/$HOST"
cd "$SRC"
CC="$TC/bin/aarch64-linux-android28-clang" AR="$TC/bin/llvm-ar" RANLIB="$TC/bin/llvm-ranlib" STRIP="$TC/bin/llvm-strip" \
  ./configure --host=aarch64-linux-android --cross-prefix="$TC/bin/llvm-" --sysroot="$TC/sysroot" \
  --enable-static --enable-pic --disable-cli --bit-depth=8 --chroma-format=420 --prefix="$OUT" >/dev/null
make -j"$(getconf _NPROCESSORS_ONLN)" >/dev/null
make install >/dev/null
echo "$COMMIT" > "$OUT/commit"
# Lähteet pois käännöksen jälkeen: kirjasto ja otsakkeet riittävät, ja levytilaa säästyy.
cd "$OUT"
rm -rf "$SRC"
