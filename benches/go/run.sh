#!/bin/sh
# Runs the decimal benchmarks of benches/decimals.rs, and the 256-bit integer
# benchmarks of checks/benches/kernels.rs, against the Go module.
#
#   ./run.sh                      uses the checkout at ../../../numeric
#   NUMERIC_GO=/path ./run.sh     uses the checkout at /path
#   ./run.sh n128 n256            runs only the packages named
#   ./run.sh int256               runs only the 256-bit integer benchmarks
set -eu

here=$(cd "$(dirname "$0")" && pwd)
src=${NUMERIC_GO:-$here/../../../numeric}
src=$(cd "$src" && pwd)

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/go.mod" <<MOD
module numericbench

go 1.27.0

require github.com/nehemming/numeric v0.0.0

replace github.com/nehemming/numeric => $src
MOD

shape() {
	case $1 in
	n128) echo "18 18" ;;
	n192) echo "18 36" ;;
	n256) echo "36 36" ;;
	n384) echo "36 72" ;;
	n512) echo "72 72" ;;
	*) echo "unknown package $1" >&2; exit 1 ;;
	esac
}

[ $# -gt 0 ] || set -- n128 n192 n256 n384 n512 int256
for pkg in "$@"; do
	if [ "$pkg" = int256 ]; then
		mkdir -p "$tmp/int256"
		cp "$here/int256_test.go.tmpl" "$tmp/int256/bench_test.go"
		continue
	fi
	set_shape=$(shape "$pkg")
	whole=${set_shape% *}
	places=${set_shape#* }
	mkdir -p "$tmp/$pkg"
	sed -e "s/PKG/$pkg/g" -e "s/WHOLE/$whole/" -e "s/PLACES/$places/" \
		"$here/bench_test.go.tmpl" > "$tmp/$pkg/bench_test.go"
done
cd "$tmp"
go mod tidy >/dev/null 2>&1 || true
go test -p 1 -run '^$' -bench . -benchmem -benchtime "${BENCHTIME:-250ms}" -count "${COUNT:-3}" ./...
