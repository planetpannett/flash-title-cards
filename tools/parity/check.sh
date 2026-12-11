#!/bin/bash
# Checks the Rust card styles against TitleCardMaker itself: both build the ImageMagick
# commands for the same 500+ cases, and every command must match.
#
# usage: TCM_DIR=/path/to/TitleCardMaker-2.16.1 tools/parity/check.sh [Module filter] [diffs to show]
# needs: python3 with TitleCardMaker's requirements installed, and ImageMagick 6 (`convert`)
set -e
: "${TCM_DIR:?set TCM_DIR to an unpacked TitleCardMaker 2.16.1}"
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WORK="${WORK:-/tmp/ftc-parity}"
mkdir -p "$WORK"
export FTC_PREDICTABLE_RANDOM=1
ASSETS="$TCM_DIR/backend/assets"
OBJECTS="$TCM_DIR/backend/app/magick/.objects"
if [ ! -f "$WORK/py_out.json" ]; then
  python3 "$HERE/make_cases.py" "$TCM_DIR/backend" "$ROOT/card-assets/sample.jpg" "$ROOT/logo.png" "$WORK/cases.json"
  python3 "$HERE/py_harness.py" "$TCM_DIR/backend" "$WORK/cases.json" "$WORK/py_out.json"
fi
(cd "$ROOT" && cargo build -q --example harness)
"$ROOT/target/debug/examples/harness" "$ASSETS" "$OBJECTS" "$WORK/cases.json" "$WORK/rs_out.json" >/dev/null
python3 "$HERE/compare.py" "$WORK/py_out.json" "$WORK/rs_out.json" "$@"
