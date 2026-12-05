#!/usr/bin/env bash
# Drives the game's built-in test harness (net.minecraft.client.harness): a headless game you script and screenshot.
# Run "tools/harness/harness.sh help" for usage; README.md next to this file documents the commands.
set -u

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PORT="${HARNESS_PORT:-25599}"
DIR="${HARNESS_DIR:-$ROOT/harness-run}"

case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) SEP=';' ;;
    *) SEP=':' ;;
esac

# The workspace is built for Java 25 and runs on it: on the JDK RetroMCP compiles with (javahome in options.cfg), else
# on the java on the PATH. (The Java 8 runtime RetroMCP's setup puts in libraries/runtime cannot run it.) HARNESS_JAVA
# runs the game on another Java; the harness client, from minecraft/bin, stays on the workspace's.
WORKSPACE_JAVA="java"
javahome="$(sed -n 's/^javahome=//p' "$ROOT/options.cfg" 2> /dev/null | tr -d '\r')"
for candidate in "$javahome/bin/java.exe" "$javahome/bin/java"; do
    if [ -n "$javahome" ] && [ -x "$candidate" ]; then
        WORKSPACE_JAVA="$candidate"
        break
    fi
done
JAVA="${HARNESS_JAVA:-$WORKSPACE_JAVA}"
# On Java 25, LWJGL 3.4 calls native code through the FFM API, and with jdk.internal.misc exported it reads and writes
# memory through the JDK's own Unsafe (its Configuration.MEMORY_BACKEND "unsafe"). Without these it warns at start-up
# and falls back to sun.misc.Unsafe, which Java 25 also warns about. HARNESS_JVM_FLAGS replaces them; "none" runs
# without, for an older Java, such as Java 8 for a build made for it.
JVM_FLAGS="${HARNESS_JVM_FLAGS:-"--enable-native-access=ALL-UNNAMED --add-exports=java.base/jdk.internal.misc=ALL-UNNAMED"}"
[ "$JVM_FLAGS" = none ] && JVM_FLAGS=""

# LWJGL 3 (tools/setup/lwjgl.tsv) finds its native libraries inside the natives jars on the class path.
LWJGL_VERSION=3.4.3
case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) NATIVES=natives-windows ;;
    Darwin) NATIVES=natives-macos ;;
    *) NATIVES=natives-linux ;;
esac
case "$(uname -m)" in
    aarch64 | arm64) NATIVES="$NATIVES-arm64" ;;
esac
LIBS=""
for module in lwjgl lwjgl-glfw lwjgl-opengl lwjgl-openal lwjgl-stb; do
    dir="libraries/org/lwjgl/$module/$LWJGL_VERSION"
    LIBS="$LIBS${LIBS:+$SEP}$dir/$module-$LWJGL_VERSION.jar${SEP}$dir/$module-$LWJGL_VERSION-$NATIVES.jar"
done
if [ -n "${HARNESS_GAME_JAR:-}" ]; then
    # A packaged client, such as a release merged into vanilla by tools/release/Release.java --merge.
    GAME_CP="$HARNESS_GAME_JAR${SEP}$LIBS"
else
    GAME_CP="minecraft/bin${SEP}minecraft/jars/deobfuscated.jar${SEP}$LIBS"
fi
CLIENT_CP="minecraft/bin"

usage() {
    cat <<EOF
Usage: tools/harness/harness.sh <action> [arguments]

  run <script>... [-- <options>]  start the game, run the scripts, write a report and exit:
                                  0 all passed, 1 something failed, 2 the game crashed, 3 timed out
  start [<options>]               start the game in the background; returns when it takes commands
  cmd <command words...>          send one command to the running game and print the reply
  cmd -                           send each line of standard input as a command
  shell                           type commands at the running game interactively
  stop                            quit the running game
  status                          whether a game is running here
  log                             the running game's output so far
  build                           recompile the game sources (RetroMCP recompile)
  help                            this text, then the game's own options

Options go to the game, e.g. --window visible, --size 1280x720, --terrain normal, --seed 42, --keep-world.
Files live in $DIR (saves, options, log; screenshots and report.txt under screenshots/).
Environment: HARNESS_DIR (game folder), HARNESS_PORT (default 25599),
HARNESS_GAME_JAR (run this client jar instead of the workspace build; relative to the project root, or absolute),
HARNESS_JAVA (the java the game runs on; by default javahome's in options.cfg, else the one on the PATH: Java 25+),
HARNESS_JVM_FLAGS (replaces the flags LWJGL wants on Java 25; "none" for an older Java),
HARNESS_JAVA_OPTS (extra options for the game's JVM, e.g. -Dprimecraft.glDebug=1 for OpenGL's own error messages).
Inside the game, 'help' lists every command: harness.sh cmd help
EOF
}

absolute() {
    case "$1" in
        /* | [A-Za-z]:*) printf '%s\n' "$1" ;;
        *) printf '%s/%s\n' "$PWD" "$1" ;;
    esac
}

client() {
    (cd "$ROOT" && "$WORKSPACE_JAVA" -cp "$CLIENT_CP" net.minecraft.client.harness.HarnessClient --port "$PORT" "$@")
}

running() {
    client --wait 0 status > /dev/null 2>&1
}

game() {
    cd "$ROOT" || exit 2
    # JVM_FLAGS and HARNESS_JAVA_OPTS hold any number of options, so they are split into words on purpose.
    # shellcheck disable=SC2086
    exec "$JAVA" -Xms512M -Xmx1G $JVM_FLAGS ${HARNESS_JAVA_OPTS:-} -cp "$GAME_CP" net.minecraft.client.harness.HarnessMain \
        --dir "$DIR" --port "$PORT" "$@"
}

action="${1:-help}"
[ $# -gt 0 ] && shift
case "$action" in
    run)
        scripts=()
        while [ $# -gt 0 ] && [ "$1" != "--" ]; do
            scripts+=(--script "$(absolute "$1")")
            shift
        done
        [ "${1:-}" = "--" ] && shift
        if [ ${#scripts[@]} -eq 0 ]; then
            echo "harness.sh run: give at least one script" >&2
            exit 64
        fi
        if running; then
            echo "A game is already running on port $PORT; stop it first, or set HARNESS_PORT" >&2
            exit 2
        fi
        mkdir -p "$DIR"
        (game "${scripts[@]}" "$@")
        ;;
    start)
        if running; then
            echo "Already running on port $PORT"
            exit 0
        fi
        mkdir -p "$DIR"
        log="$DIR/harness.log"
        (game "$@") > "$log" 2>&1 < /dev/null &
        pid=$!
        disown "$pid" 2> /dev/null || true
        echo "$pid" > "$DIR/harness.pid"
        # Wait for the game to take commands, or to die trying.
        for _ in $(seq 1 240); do
            if ! kill -0 "$pid" 2> /dev/null; then
                echo "The game exited during start-up; its output:" >&2
                tail -n 40 "$log" >&2
                exit 2
            fi
            if running; then
                grep -h "^\[harness\] ready" "$log"
                exit 0
            fi
            sleep 0.5
        done
        echo "The game did not become ready within 2 minutes; see $log" >&2
        exit 3
        ;;
    cmd)
        if [ $# -eq 0 ]; then
            echo "harness.sh cmd: give a command, or - to read commands from standard input" >&2
            exit 64
        fi
        if [ "$1" = "-" ]; then
            client --wait 5
        else
            client --wait 5 "$@"
        fi
        ;;
    shell)
        echo "Type commands ('help' lists them); end with Ctrl-D."
        client --wait 5
        ;;
    stop)
        if ! running; then
            echo "Not running"
            exit 0
        fi
        client quit
        for _ in $(seq 1 60); do
            running || { echo "Stopped"; exit 0; }
            sleep 0.5
        done
        echo "Still running after 30 seconds" >&2
        exit 1
        ;;
    status)
        if running; then
            client status
        else
            echo "Not running (port $PORT)"
            exit 1
        fi
        ;;
    log)
        cat "$DIR/harness.log"
        ;;
    build)
        cd "$ROOT" || exit 2
        java -jar RetroMCP-Java-CLI.jar recompile 2>&1 | grep -v -e '^ \(Client\|Server\) ' -e '^Changing language'
        exit "${PIPESTATUS[0]}"
        ;;
    help | -h | --help)
        usage
        echo
        (cd "$ROOT" && "$JAVA" -cp "$GAME_CP" net.minecraft.client.harness.HarnessMain --help 2>&1)
        ;;
    *)
        echo "Unknown action '$action'" >&2
        usage >&2
        exit 64
        ;;
esac
