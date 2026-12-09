#!/usr/bin/env bash
# Drives the game's test harness (pc_harness): a headless game you script and screenshot. The same actions, options
# and scripts as the Java game's tools/harness/harness.sh; the game it starts is this repository's.
# Run "tools/harness/harness.sh help" for usage.
set -u

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PORT="${HARNESS_PORT:-25599}"
DIR="${HARNESS_DIR:-$ROOT/harness-run}"
PROFILE="${HARNESS_PROFILE:-dev}"

# The game's binary: HARNESS_BIN, or primecraft-harness from cargo's target folder (built on first use).
target_dir() {
    (cd "$ROOT" && cargo metadata --format-version 1 --no-deps 2> /dev/null) |
        sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' | sed 's/\\\\/\//g'
}
binary() {
    if [ -n "${HARNESS_BIN:-}" ]; then
        printf '%s\n' "$HARNESS_BIN"
        return
    fi
    local dir profile_dir exe
    dir="$(target_dir)"
    [ -n "$dir" ] || dir="$ROOT/target"
    profile_dir=debug
    [ "$PROFILE" = dev ] || profile_dir="$PROFILE"
    exe="$dir/$profile_dir/primecraft-harness"
    [ -x "$exe.exe" ] && exe="$exe.exe"
    if [ ! -x "$exe" ]; then
        (cd "$ROOT" && cargo build -q --profile "$PROFILE" -p primecraft-harness) >&2 || exit 2
        [ -x "$exe.exe" ] && exe="$exe.exe"
    fi
    printf '%s\n' "$exe"
}

usage() {
    cat <<USAGE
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
  build                           build the game (cargo build -p primecraft-harness)
  help                            this text, then the game's own options

Options go to the game, e.g. --window visible, --size 1280x720, --terrain normal, --seed 42, --keep-world, --exact.
Files live in $DIR (saves, options, log; screenshots and report.txt under screenshots/).
Environment: HARNESS_DIR (game folder), HARNESS_PORT (default 25599),
HARNESS_PROFILE (the cargo profile the game is built with: dev, the default, or release),
HARNESS_BIN (run this binary instead of the one cargo builds).
Inside the game, 'help' lists every command: harness.sh cmd help
USAGE
}

absolute() {
    case "$1" in
        /* | [A-Za-z]:*) printf '%s\n' "$1" ;;
        *) printf '%s/%s\n' "$PWD" "$1" ;;
    esac
}

client() {
    "$(binary)" client --port "$PORT" "$@"
}

running() {
    client --wait 0 status > /dev/null 2>&1
}

game() {
    local exe
    exe="$(binary)" || exit 2
    cd "$ROOT" || exit 2
    exec "$exe" --dir "$DIR" --port "$PORT" "$@"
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
        binary > /dev/null || exit 2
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
        cargo build --profile "$PROFILE" -p primecraft-harness
        ;;
    help | -h | --help)
        usage
        echo
        "$(binary)" --help 2>&1
        ;;
    *)
        echo "Unknown action '$action'" >&2
        usage >&2
        exit 64
        ;;
esac
