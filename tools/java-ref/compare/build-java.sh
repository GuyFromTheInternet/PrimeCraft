#!/usr/bin/env bash
# Builds the Java PrimeCraft client for comparing pictures: from the Java project's sources into this repository's
# target/java-build/classes, for the harness to run in exact mode (CLAUDE.md, "Comparing with the Java game").
#
# The patches next to this script go into copies of the files they change, made under target/java-build/patched, and
# those copies are built in place of the originals. Nothing under the Java project changes.
#   particles-clear.patch  the harness's `particles clear`: takes the particles away, as a held Rust picture does.
set -euo pipefail

M=${PRIMECRAFT_JAVA:-D:/Downoloads/MinecraftMod}
JDK=${PRIMECRAFT_JDK:-"C:/Program Files/Java/jdk-25"}
HERE=$(cd "$(dirname "$0")" && pwd)
# javac is a Windows program: it needs D:/... paths, which `pwd -W` gives in Git Bash.
P=$(cd "$HERE/../../.." && (pwd -W 2>/dev/null || pwd))
B="$P/target/java-build"

LIBS=""
for m in lwjgl lwjgl-glfw lwjgl-opengl lwjgl-openal lwjgl-stb; do
    d="$M/libraries/org/lwjgl/$m/3.4.3"
    LIBS="$LIBS${LIBS:+;}$d/$m-3.4.3.jar;$d/$m-3.4.3-natives-windows.jar"
done

rm -rf "$B/classes" "$B/patched"
mkdir -p "$B/classes" "$B/patched"
for patch in "$HERE"/*.patch; do
    file=$(sed -n 's|^+++ b/||p' "$patch" | head -1)
    mkdir -p "$B/patched/$(dirname "$file")"
    cp "$M/minecraft/src/$file" "$B/patched/$file"
    patch --quiet --forward "$B/patched/$file" "$patch"
done

(cd "$M/minecraft/src" && find . -name '*.java' | sed 's|^\./||') | while read -r f; do
    if [ -f "$B/patched/$f" ]; then echo "$B/patched/$f"; else echo "$M/minecraft/src/$f"; fi
done > "$B/sources.txt"

"$JDK/bin/javac" -nowarn -encoding UTF-8 -d "$B/classes" -cp "$LIBS;$M/minecraft/jars/deobfuscated.jar" @"$B/sources.txt"
echo "built $B/classes ($(grep -c . "$B/sources.txt") sources, $(ls "$HERE"/*.patch | wc -l) patched)"
