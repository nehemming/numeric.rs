module numericgolden

go 1.27.0

// The Go module is read from a checkout beside this repository. Set
// NUMERIC_GO when running run.sh to use one elsewhere.
replace (
	github.com/nehemming/numeric => ../../../../numeric
	github.com/nehemming/numeric/encoding/nproto => ../../../../numeric/encoding/nproto
)

require (
	github.com/nehemming/numeric v0.0.0
	github.com/nehemming/numeric/encoding/nproto v0.0.0
	google.golang.org/genproto v0.0.0-20250303144028-a0af3efb3deb
	google.golang.org/protobuf v1.36.11
)
