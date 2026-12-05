#!/usr/bin/env bash
# Draws the scenes in scenes.txt with two builds and compares the pictures, pair by pair:
#   tools/harness/ab/run.sh <reference classes> <candidate classes> [tolerance] [max-percent] [max-patch]
# Each build is a folder of compiled classes (build/perf/build-ref.sh and build/perf/build.sh make them). Both draw from
# a copy of the same saved world, made once by template.txt with the reference build (delete build/perf/abworld-template
# to make it again). Pictures go to harness-ab-ref and harness-ab-dev; differences, in red, to harness-ab-dev.
# REF_JAVA and DEV_JAVA draw one side on another Java, and REF_JVM_FLAGS and DEV_JVM_FLAGS replace its JVM flags
# (harness.sh's HARNESS_JAVA and HARNESS_JVM_FLAGS), e.g. REF_JAVA=libraries/runtime/jre-legacy/bin/java.exe
# REF_JVM_FLAGS=none for a build made for Java 8.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && (pwd -W 2>/dev/null || pwd))"
cd "$ROOT" || exit 2
REF="$(cd "${1:?reference classes}" && (pwd -W 2>/dev/null || pwd))"
DEV="$(cd "${2:?candidate classes}" && (pwd -W 2>/dev/null || pwd))"
TOL="${3:-16}"
MAX="${4:-1.0}"
PATCH="${5:-32}"
JAR="$ROOT/minecraft/jars/deobfuscated.jar"
TEMPLATE=build/perf/abworld-template

run() { # <classes> <dir> <port> <script> <java> <jvm flags>
    rm -rf "$2/screenshots"
    HARNESS_JAVA="$5" HARNESS_JVM_FLAGS="$6" HARNESS_PORT="$3" HARNESS_DIR="$ROOT/$2" HARNESS_GAME_JAR="$1;$JAR" \
        timeout 1800 tools/harness/harness.sh run "$4" > "$2.log" 2>&1
}

if [ ! -d "$TEMPLATE/abworld" ]; then
    echo "making the world template with the reference build"
    rm -rf harness-ab-template && mkdir -p harness-ab-template
    run "$REF" harness-ab-template 25612 tools/harness/ab/template.txt "${REF_JAVA:-}" "${REF_JVM_FLAGS:-}" \
        || { tail -20 harness-ab-template.log; exit 2; }
    mkdir -p "$TEMPLATE" && cp -r harness-ab-template/saves/abworld "$TEMPLATE/"
fi

for side in ref dev; do
    dir="harness-ab-$side"
    rm -rf "$dir" && mkdir -p "$dir/saves" && cp -r "$TEMPLATE/abworld" "$dir/saves/"
    classes="$REF"; port=25612; java="${REF_JAVA:-}"; flags="${REF_JVM_FLAGS:-}"
    if [ "$side" = dev ]; then
        classes="$DEV"; port=25613; java="${DEV_JAVA:-}"; flags="${DEV_JVM_FLAGS:-}"
    fi
    echo "drawing the scenes with the $side build"
    run "$classes" "$dir" "$port" tools/harness/ab/scenes.txt "$java" "$flags" \
        || { echo "the $side run failed:"; grep -E "FAIL|ERROR|crash" "$dir.log" | head -20; }
done

compare="$ROOT/harness-ab-dev/compare.txt"
echo "reset" > "$compare"
for shot in harness-ab-ref/screenshots/ab-*.png; do
    name="$(basename "$shot" .png)"
    case "$name" in *-diff) continue ;; esac
    # Fire and lava animate, and their particles fly at random: scenes with them may differ there between any two runs.
    patch="$PATCH"
    case "$name" in ab-nether) patch=400 ;; ab-room) patch=96 ;; esac
    echo "assert image $ROOT/harness-ab-dev/screenshots/$name.png $ROOT/$shot tolerance=$TOL max=$MAX patch=$patch diff=$name-diff" >> "$compare"
done
HARNESS_JAVA="${DEV_JAVA:-}" HARNESS_JVM_FLAGS="${DEV_JVM_FLAGS:-}" HARNESS_PORT=25613 HARNESS_DIR="$ROOT/harness-ab-dev" HARNESS_GAME_JAR="$DEV;$JAR" timeout 600 tools/harness/harness.sh run "$compare" > harness-ab-compare.log 2>&1
status=$?
grep -E "^\s+> assert|pixels differ|ok:|FAILED" harness-ab-compare.log | sed 's#'"$ROOT"'/##g'
exit $status
