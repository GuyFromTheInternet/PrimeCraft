#!/usr/bin/env python3
"""Builds the Java game for exact A/B runs against the port, and prints how to run its harness.

    python tools/java-ref/exact_harness.py [JAVA_ROOT]     (JAVA_ROOT defaults to D:/Downoloads/MinecraftMod)

Everything it writes goes under this repository's target/java-exact/; nothing under JAVA_ROOT changes, and no Java
source is copied into the repository.

1. It compiles PrimeCraft's client (minecraft/src) into target/java-exact/classes. minecraft/bin is older than the
   exact-run switch (util.Randoms, -Dprimecraft.exact=true), so exact runs need this build.
2. It compiles one patched class over it, into target/java-exact/patched: Level, with its set of waiting block ticks
   keyed by place and block.

Why the patch. Level keeps its waiting block ticks twice: in a TreeSet ordered by TickNextTickData.compareTo (due time,
then a counter) and in a HashSet that stops a block being scheduled twice at once (equals: place and block). The
hash code collides often: x and x + 128 share one. On Java 8 and later, a HashMap bucket of 8 or more collisions
becomes a tree ordered by compareTo when the keys are Comparable, and a lookup then goes down one side only. Since
compareTo disagrees with equals, the lookup can miss an entry that is there: with 40 colliding ticks, 32 of 40
lookups miss. The game then schedules the same block twice. b1.7.3 ran on Java 6, which had no such trees, so its
check never missed. A world with many waiting ticks (a few hundred chunks just made) shows it within one tick. The
port keeps b1.7.3's check; the patch gives the Java game the same, by keying the set with a List of the four fields,
which is not Comparable, so a lookup searches the whole tree.

The harness then runs with (Windows paths; Git Bash's /d/... paths are skipped by Java without a word):

    HARNESS_GAME_JAR="<printed below>" HARNESS_JAVA_OPTS=-Dprimecraft.exact=true \\
      HARNESS_DIR="$PWD/target/java-harness" HARNESS_PORT=<25600 + package> \\
      HARNESS_JAVA="C:/Program Files/Java/jdk-25/bin/java.exe" \\
      JAVA_ROOT/tools/harness/harness.sh run <script> -- --no-world --size 320x240

crates/server/tests/world_hash.rs gives the script that its hashes came from.
"""

import os
import subprocess
import sys

JAVAC = "C:/Program Files/Java/jdk-25/bin/javac"
LWJGL = ["lwjgl", "lwjgl-glfw", "lwjgl-opengl", "lwjgl-openal", "lwjgl-stb"]

# The patch to Level.java: (text in PrimeCraft's source, its replacement). Each must occur exactly once.
PATCH = [
    (
        "private Set<TickNextTickData> tickNextTickSet = new HashSet<>();",
        "private Set<java.util.List<Integer>> tickNextTickSet = new HashSet<>();\n\n"
        "    private static java.util.List<Integer> tickKey(TickNextTickData td) {\n"
        "        return java.util.List.of(td.x, td.y, td.z, td.tileId);\n"
        "    }",
    ),
    ("if (!this.tickNextTickSet.contains(td)) {", "if (!this.tickNextTickSet.contains(tickKey(td))) {"),
    ("this.tickNextTickSet.add(td);", "this.tickNextTickSet.add(tickKey(td));"),
    ("this.tickNextTickSet.remove(td);", "this.tickNextTickSet.remove(tickKey(td));"),
]


def main():
    java_root = (sys.argv[1] if len(sys.argv) > 1 else "D:/Downoloads/MinecraftMod").replace("\\", "/")
    repo = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))).replace("\\", "/")
    out = f"{repo}/target/java-exact"
    src = f"{java_root}/minecraft/src"
    libs = []
    for m in LWJGL:
        d = f"{java_root}/libraries/org/lwjgl/{m}/3.4.3"
        libs += [f"{d}/{m}-3.4.3.jar", f"{d}/{m}-3.4.3-natives-windows.jar"]
    deobf = f"{java_root}/minecraft/jars/deobfuscated.jar"
    os.makedirs(out, exist_ok=True)

    sources = []
    for root, _, files in os.walk(src):
        sources += [os.path.join(root, f).replace("\\", "/") for f in files if f.endswith(".java")]
    with open(f"{out}/sources.txt", "w", encoding="utf-8") as f:
        f.write("\n".join(sources) + "\n")
    cp = ";".join(libs + [deobf])
    subprocess.run(
        [JAVAC, "-nowarn", "-encoding", "UTF-8", "-d", f"{out}/classes", "-cp", cp, f"@{out}/sources.txt"], check=True
    )

    level = f"{src}/net/minecraft/world/level/Level.java"
    with open(level, encoding="utf-8") as f:
        text = f.read()
    for old, new in PATCH:
        if text.count(old) != 1:
            sys.exit(f"Level.java has changed: {old!r} occurs {text.count(old)} times")
        text = text.replace(old, new)
    patched_src = f"{out}/patched-src/net/minecraft/world/level"
    os.makedirs(patched_src, exist_ok=True)
    with open(f"{patched_src}/Level.java", "w", encoding="utf-8") as f:
        f.write(text)
    subprocess.run(
        [JAVAC, "-nowarn", "-encoding", "UTF-8", "-d", f"{out}/patched", "-cp", f"{out}/classes;{cp}",
         f"{patched_src}/Level.java"],
        check=True,
    )

    jar = ";".join([f"{out}/patched", f"{out}/classes", src, f"{java_root}/minecraft/bin", deobf])
    print(f"HARNESS_GAME_JAR={jar}")


if __name__ == "__main__":
    main()
