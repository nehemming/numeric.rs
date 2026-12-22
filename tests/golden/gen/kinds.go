package main

import (
	"math/rand"

	"github.com/nehemming/numeric"
	"github.com/nehemming/numeric/encoding/nproto"
	"google.golang.org/protobuf/proto"
)

func nprotoN128(v numeric.N128) proto.Message { return nproto.NewN128(v) }

func readN128(b []byte) (numeric.N128, error) { return (&nproto.N128{Value: b}).AsN128() }

// othersN128 writes v as each of the wider decimal types.
func othersN128(v numeric.N128) []string {
	return []string{
		"to_n192=" + bin(numeric.N192FromN128(v)),
		"to_n256=" + bin(numeric.N256FromN128(v)),
		"to_n384=" + bin(numeric.N384FromN128(v)),
		"to_n512=" + bin(numeric.N512FromN128(v)),
	}
}

// foreignBinary returns the binary forms of the text as the decimal types a
// message may carry, when the text is one they read.
func foreignBinary(r *rand.Rand, text string) [][]byte {
	var out [][]byte
	if v, err := numeric.N128FromString(text); err == nil {
		out = append(out, must2(v.MarshalBinary()))
	}
	if v, err := numeric.N192FromString(text); err == nil {
		out = append(out, must2(v.MarshalBinary()))
	}
	if v, err := numeric.N256FromString(text); err == nil {
		out = append(out, must2(v.MarshalBinary()))
	}
	if r.Intn(8) == 0 {
		// Damage one of them.
		b := out[r.Intn(len(out))]
		b[r.Intn(len(b))] ^= 1 << r.Intn(8)
	}
	return out
}

// wideForeign returns the binary forms of the text as the decimal types
// whose bytes an N384 or N512 message must tell apart: its own, the other
// wide type's, and the three narrower ones, none of which it reads.
func wideForeign(r *rand.Rand, text string) [][]byte {
	out := foreignBinary(r, text)
	if v, err := numeric.N384FromString(text); err == nil {
		out = append(out, must2(v.MarshalBinary()))
	}
	if v, err := numeric.N512FromString(text); err == nil {
		out = append(out, must2(v.MarshalBinary()))
	}
	if r.Intn(8) == 0 {
		// Damage one of them.
		b := out[r.Intn(len(out))]
		b[r.Intn(len(b))] ^= 1 << r.Intn(8)
	}
	return out
}

func n192Kind() dkind[numeric.N192] {
	type T = numeric.N192
	return dkind[T]{
		name: "n192", whole: 18, places: 36, seed: 1192,
		fromStr:   numeric.N192FromString,
		parse:     numeric.N192Parse,
		fromInt:   numeric.N192FromInt,
		fromFloat: numeric.N192FromFloat64,
		sum:       numeric.N192Sum,
		avg:       numeric.N192Avg,
		band: func(dst, items []level[T], step T, mode numeric.RoundMode) []level[T] {
			return numeric.N192Band(dst, items, step, mode, func(l *level[T]) *T { return &l.price }, merge[T])
		},
		fromI128:      numeric.N192FromI128,
		fromU128:      numeric.N192FromU128,
		fromI256:      numeric.N192FromI256,
		fromU256:      numeric.N192FromU256,
		message:       func(v T) proto.Message { return nproto.NewN192(v) },
		read:          func(b []byte) (T, error) { return (&nproto.N192{Value: b}).AsN192() },
		unmarshalJSON: func(v *T, data []byte) error { return v.UnmarshalJSON(data) },
		unmarshalBin:  func(v *T, data []byte) error { return v.UnmarshalBinary(data) },
		others: func(v T) []string {
			return []string{
				"to_n128=" + bin(v.N128()),
				"to_n256=" + bin(numeric.N256FromN192(v)),
				"to_n384=" + bin(numeric.N384FromN192(v)),
				"to_n512=" + bin(numeric.N512FromN192(v)),
			}
		},
	}
}

func n256Kind() dkind[numeric.N256] {
	type T = numeric.N256
	return dkind[T]{
		name: "n256", whole: 36, places: 36, seed: 1256,
		fromStr:   numeric.N256FromString,
		parse:     numeric.N256Parse,
		fromInt:   numeric.N256FromInt,
		fromFloat: numeric.N256FromFloat64,
		sum:       numeric.N256Sum,
		avg:       numeric.N256Avg,
		band: func(dst, items []level[T], step T, mode numeric.RoundMode) []level[T] {
			return numeric.N256Band(dst, items, step, mode, func(l *level[T]) *T { return &l.price }, merge[T])
		},
		fromI128:      numeric.N256FromI128,
		fromU128:      numeric.N256FromU128,
		fromI256:      numeric.N256FromI256,
		fromU256:      numeric.N256FromU256,
		message:       func(v T) proto.Message { return nproto.NewN256(v) },
		read:          func(b []byte) (T, error) { return (&nproto.N256{Value: b}).AsN256() },
		unmarshalJSON: func(v *T, data []byte) error { return v.UnmarshalJSON(data) },
		unmarshalBin:  func(v *T, data []byte) error { return v.UnmarshalBinary(data) },
		others: func(v T) []string {
			return []string{
				"to_n128=" + bin(v.N128()),
				"to_n192=" + bin(v.N192()),
				"to_n384=" + bin(numeric.N384FromN256(v)),
				"to_n512=" + bin(numeric.N512FromN256(v)),
			}
		},
	}
}

func n384Kind() dkind[numeric.N384] {
	type T = numeric.N384
	return dkind[T]{
		name: "n384", whole: 36, places: 72, seed: 1384,
		fromStr:   numeric.N384FromString,
		parse:     numeric.N384Parse,
		fromInt:   numeric.N384FromInt,
		fromFloat: numeric.N384FromFloat64,
		sum:       numeric.N384Sum,
		avg:       numeric.N384Avg,
		band: func(dst, items []level[T], step T, mode numeric.RoundMode) []level[T] {
			return numeric.N384Band(dst, items, step, mode, func(l *level[T]) *T { return &l.price }, merge[T])
		},
		fromI128:      numeric.N384FromI128,
		fromU128:      numeric.N384FromU128,
		fromI256:      numeric.N384FromI256,
		fromU256:      numeric.N384FromU256,
		message:       func(v T) proto.Message { return nproto.NewN384(v) },
		read:          func(b []byte) (T, error) { return (&nproto.N384{Value: b}).AsN384() },
		foreign:       wideForeign,
		unmarshalJSON: func(v *T, data []byte) error { return v.UnmarshalJSON(data) },
		unmarshalBin:  func(v *T, data []byte) error { return v.UnmarshalBinary(data) },
		others: func(v T) []string {
			return []string{
				"to_n128=" + bin(v.N128()),
				"to_n192=" + bin(v.N192()),
				"to_n256=" + bin(v.N256()),
				"to_n512=" + bin(numeric.N512FromN384(v)),
			}
		},
	}
}

func n512Kind() dkind[numeric.N512] {
	type T = numeric.N512
	return dkind[T]{
		name: "n512", whole: 72, places: 72, seed: 1512,
		fromStr:   numeric.N512FromString,
		parse:     numeric.N512Parse,
		fromInt:   numeric.N512FromInt,
		fromFloat: numeric.N512FromFloat64,
		sum:       numeric.N512Sum,
		avg:       numeric.N512Avg,
		band: func(dst, items []level[T], step T, mode numeric.RoundMode) []level[T] {
			return numeric.N512Band(dst, items, step, mode, func(l *level[T]) *T { return &l.price }, merge[T])
		},
		fromI128:      numeric.N512FromI128,
		fromU128:      numeric.N512FromU128,
		fromI256:      numeric.N512FromI256,
		fromU256:      numeric.N512FromU256,
		message:       func(v T) proto.Message { return nproto.NewN512(v) },
		read:          func(b []byte) (T, error) { return (&nproto.N512{Value: b}).AsN512() },
		foreign:       wideForeign,
		unmarshalJSON: func(v *T, data []byte) error { return v.UnmarshalJSON(data) },
		unmarshalBin:  func(v *T, data []byte) error { return v.UnmarshalBinary(data) },
		others: func(v T) []string {
			return []string{
				"to_n128=" + bin(v.N128()),
				"to_n192=" + bin(v.N192()),
				"to_n256=" + bin(v.N256()),
				"to_n384=" + bin(v.N384()),
			}
		},
	}
}
