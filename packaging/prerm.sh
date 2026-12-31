#!/bin/sh
set -eu

binary="${DPKG_ROOT:-}/usr/bin/bargen"
if [ "${1:-}" = remove ] && [ -f "$binary" ]; then
    if ! start-stop-daemon --stop --quiet --oknodo --exec "$binary" --retry=TERM/10; then
        echo 'Could not stop Bargen. Close its windows and retry removal.' >&2
        exit 1
    fi
fi
