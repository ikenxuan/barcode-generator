#!/usr/bin/env bash
set -euo pipefail
export DPKG_ROOT
DPKG_ROOT=$(mktemp -d)
cleanup() {
    for process in $(jobs -p); do
        kill -TERM "$process" 2>/dev/null || true
        kill -CONT "$process" 2>/dev/null || true
    done
    rm -rf -- "$DPKG_ROOT"
}
trap cleanup EXIT
dpkg-deb --control "${1:?path to deb}" "$DPKG_ROOT/DEBIAN"
prerm="$DPKG_ROOT/DEBIAN/prerm"
test -x "$prerm"
binary="$DPKG_ROOT/usr/bin/bargen"
install -Dm755 /bin/sleep "$binary"
install -Dm755 /bin/sleep "$DPKG_ROOT/other/bargen"

launch() {
    local executable=$1
    "$executable" 60 &
    local pid=$!
    for attempt in {1..100}; do
        if [[ /proc/$pid/exe -ef $executable ]]; then return 0; fi
        sleep 0.01
    done
    echo "Timed out waiting for process $pid to run $executable" >&2
    exit 1
}

launch "$binary"
first=$!
launch "$binary"
second=$!
launch "$DPKG_ROOT/other/bargen"
other=$!

"$prerm" upgrade 2.0.1
kill -0 "$first"
kill -0 "$second"
kill -0 "$other"
"$prerm" remove
for process in "$first" "$second"; do
    status=0
    wait "$process" || status=$?
    test "$status" -eq 143
done
"$prerm" remove
kill -0 "$other"

launch "$binary"
stuck=$!
kill -STOP "$stuck"
if output=$("$prerm" remove 2>&1); then
    echo 'A stopped process did not block package removal.' >&2
    exit 1
fi
grep -q 'Close its windows and retry removal.' <<< "$output"
kill -CONT "$stuck"
"$prerm" remove
kill -0 "$other"
printf 'Debian pre-removal hook checks passed.\n'
