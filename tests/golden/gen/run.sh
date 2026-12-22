#!/bin/sh
# Regenerates the golden vectors in the directory above from the Go module.
#
#   ./run.sh                      uses the checkout at ../../../../numeric
#   NUMERIC_GO=/path ./run.sh     uses the checkout at /path
set -eu

here=$(cd "$(dirname "$0")" && pwd)
src=${NUMERIC_GO:-$here/../../../../numeric}
src=$(cd "$src" && pwd)
commit=$(git -C "$src" rev-parse --short HEAD)

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp "$here/go.mod" "$tmp/go.mod"
cp "$here/go.sum" "$tmp/go.sum"
go mod edit -modfile="$tmp/go.mod" \
	-replace="github.com/nehemming/numeric=$src" \
	-replace="github.com/nehemming/numeric/encoding/nproto=$src/encoding/nproto"

cd "$here"
go run -modfile="$tmp/go.mod" . -commit "$commit" -out "$here/.."
