#!/bin/bash
# Builds Cartshard for Windows (.exe) and Linux (.AppImage) in target/packages, with the licences of what is inside and their SHA-256
# checksums. Publish the four files together: a .exe alone would not carry the licences.
# Needs: gcc, g++, objdump, x86_64-w64-mingw32-g++ from Debian, curl, python3, and the Rust target x86_64-pc-windows-gnu.
# On a PC with 8 GB of memory, set CARGO_BUILD_JOBS=2: a large library can use up the memory.
# The .exe is made on Linux too, and was tested on Windows 11.
# Wiki: Windows-and-Linux.
set -euo pipefail
cd "$(dirname "$0")/.."

out=target/packages
tools=target/packaging
mkdir -p "$out" "$tools"

# fetch <name> <address> <SHA-256>: downloads a file once, and refuses any other content.
fetch() {
    if ! echo "$3  $tools/$1" | sha256sum --check --status 2>/dev/null; then
        curl --fail --silent --show-error --location --output "$tools/$1.new" "$2"
        echo "$3  $tools/$1.new" | sha256sum --check --quiet
        mv "$tools/$1.new" "$tools/$1"
    fi
    chmod +x "$tools/$1"
}

github=https://github.com/AppImage
fetch appimagetool "$github/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage" \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
fetch runtime "$github/type2-runtime/releases/download/20251108/runtime-x86_64" \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

fetch runtime-licence.txt https://raw.githubusercontent.com/AppImage/type2-runtime/20251108/LICENSE \
    aa154fc9070614bbe7921f89db11efd1dba7a1f3a41685958110e2230f9c0ca1
fetch MPL-2.0.txt https://raw.githubusercontent.com/spdx/license-list-data/v3.27.0/text/MPL-2.0.txt \
    66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172
packaging/licences.py "$tools" "$out/LICENCES.txt"

# The paths of this PC stay out of the packages.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build -C strip=symbols"

# The RetroArch filters use a library in C++. Its runtime goes inside the program, so there is still nothing to install.
export CXXSTDLIB=static=stdc++
# build <target> <C++ compiler> [options of rustc for the program itself]
build() {
    local target=$1 runtime
    runtime=$(dirname "$("$2" -print-file-name=libstdc++.a)")
    shift 2
    RUSTFLAGS="$RUSTFLAGS -L native=$runtime" \
        cargo rustc --release --locked --package cartshard-player --features retroarch --target "$target" -- "$@"
}

build x86_64-pc-windows-gnu x86_64-w64-mingw32-g++
cp target/x86_64-pc-windows-gnu/release/cartshard-player.exe "$out/Cartshard.exe"

# On this PC, C++ code asks for the versions of these functions that came with glibc 2.38. The older ones do the same here.
gcc -std=c11 -O2 -c -x c -o "$tools/older.o" - <<'END'
#include <stdlib.h>
long __isoc23_strtol(const char *text, char **end, int base) { return strtol(text, end, base); }
unsigned long __isoc23_strtoul(const char *text, char **end, int base) { return strtoul(text, end, base); }
END
build x86_64-unknown-linux-gnu g++ -C link-arg="$PWD/$tools/older.o"
# Linux refuses to start a program that needs a newer glibc, except for the functions marked "w", that it can do without.
if objdump -T target/x86_64-unknown-linux-gnu/release/cartshard-player | grep -v ' w ' | grep -E 'GLIBC_2\.(3[6-9]|[4-9][0-9])'; then
    echo "The AppImage would need more than glibc 2.35: see above." >&2
    exit 1
fi
app=$tools/Cartshard.AppDir
mkdir -p "$app/usr/bin" "$app/usr/share/doc/cartshard"
cp target/x86_64-unknown-linux-gnu/release/cartshard-player "$app/usr/bin/"
cp packaging/cartshard.desktop packaging/cartshard.svg "$app/"
cp "$out/LICENCES.txt" "$app/usr/share/doc/cartshard/"
ln -sf usr/bin/cartshard-player "$app/AppRun"
# Without FUSE, the tool has to unpack itself.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tools/appimagetool" --no-appstream \
    --runtime-file "$tools/runtime" "$app" "$out/Cartshard.AppImage"

cd "$out"
sha256sum Cartshard.exe Cartshard.AppImage LICENCES.txt | tee SHA256SUMS
