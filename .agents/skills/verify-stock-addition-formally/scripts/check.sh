#!/usr/bin/env bash
set -euo pipefail

: "${TLA2TOOLS:?Set TLA2TOOLS to an absolute path to the TLC 1.7.4 tla2tools.jar}"
checksum=$(shasum -a 256 < "$TLA2TOOLS")
if [[ ${checksum%% *} != 936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88 ]]; then
  printf '%s\n' 'Expected the upstream TLC 1.7.4 release jar.' >&2
  exit 2
fi

model_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
run_dir=$(mktemp -d "${TMPDIR:-/tmp}/stock-addition-tlc.XXXXXX")
trap 'rm -rf -- "$run_dir"' EXIT
cp "$model_dir"/StockAddition.{tla,cfg} "$run_dir/"
cd "$run_dir"
"${JAVA:-java}" -XX:+UseParallelGC -cp "$TLA2TOOLS" tlc2.TLC -workers 1 -fp 0 StockAddition.tla
