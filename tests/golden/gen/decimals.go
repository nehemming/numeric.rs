package main

import (
	"bufio"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"math/rand"
	"os"
	"path/filepath"
	"strconv"
	"strings"

	"github.com/nehemming/numeric"
	"google.golang.org/protobuf/proto"
)

// decimal is what the five decimal types have in common.
type decimal[T any] interface {
	Add(T) T
	Sub(T) T
	Mul(T) T
	Div(T) T
	DivRem(T) (T, T)
	Mod(T) T
	Pow(int) T
	Neg() T
	Abs() T
	Round(int, numeric.RoundMode) T
	Truncate(int) T
	RoundSignificant(int, numeric.RoundMode) T
	Precision() int
	Scale() int
	Floor() T
	Ceil() T
	Quantize(T, numeric.RoundMode) T
	Cmp(T) int
	IsEqual(T) bool
	IsLessThan(T) bool
	IsLessThanEqual(T) bool
	IsGreaterThan(T) bool
	IsGreaterEqual(T) bool
	Min(T) T
	Max(T) T
	Sign() int
	IsZero() bool
	IsNegative() bool
	IsPositive() bool
	IsInteger() bool
	IsNaN() bool
	HasOverflow() bool
	HasUnderflow() bool
	IsTruncated() bool
	IsApproximate() bool
	IsExact() bool
	AsExact() T
	Int() int64
	Int64() (int64, bool)
	Float64() float64
	String() string
	StringFixed(int) string
	MarshalBinary() ([]byte, error)
	MarshalJSON() ([]byte, error)
	I128() (numeric.I128, bool)
	U128() (numeric.U128, bool)
	I256() (numeric.I256, bool)
	U256() (numeric.U256, bool)
}

// level is an item to band: a price and a quantity.
type level[T any] struct{ price, qty T }

// dkind is one decimal type: its shape and the functions of its package.
type dkind[T decimal[T]] struct {
	name          string
	whole, places int
	seed          int64
	fromStr       func(string) (T, error)
	parse         func(string) (T, error)
	fromInt       func(int64) T
	fromFloat     func(float64) T
	sum           func(...T) T
	avg           func(...T) T
	band          func(dst, items []level[T], step T, mode numeric.RoundMode) []level[T]
	fromI128      func(numeric.I128) T
	fromU128      func(numeric.U128) T
	fromI256      func(numeric.I256) T
	fromU256      func(numeric.U256) T
	message       func(T) proto.Message   // nil if the type has no message
	read          func([]byte) (T, error) // a message with these bytes as its value
	// foreign returns the binary forms of a text as the types a message
	// may be sent the bytes of. Nil means foreignBinary.
	foreign       func(r *rand.Rand, text string) [][]byte
	unmarshalJSON func(*T, []byte) error
	unmarshalBin  func(*T, []byte) error
	// others writes the value converted to each of the other decimal types,
	// as name=binary fields.
	others func(T) []string
}

func bin[T decimal[T]](v T) string {
	b, _ := v.MarshalBinary()
	return hex.EncodeToString(b)
}

func merge[T decimal[T]](b, l *level[T]) { b.qty = b.qty.Add(l.qty) }

func n128Kind() dkind[numeric.N128] {
	type T = numeric.N128
	return dkind[T]{
		name: "n128", whole: 18, places: 18, seed: 1128,
		fromStr:   numeric.N128FromString,
		parse:     numeric.N128Parse,
		fromInt:   numeric.N128FromInt,
		fromFloat: numeric.N128FromFloat64,
		sum:       numeric.N128Sum,
		avg:       numeric.N128Avg,
		band: func(dst, items []level[T], step T, mode numeric.RoundMode) []level[T] {
			return numeric.N128Band(dst, items, step, mode, func(l *level[T]) *T { return &l.price }, merge[T])
		},
		fromI128:      numeric.N128FromI128,
		fromU128:      numeric.N128FromU128,
		fromI256:      numeric.N128FromI256,
		fromU256:      numeric.N128FromU256,
		message:       func(v T) proto.Message { return nprotoN128(v) },
		read:          readN128,
		unmarshalJSON: func(v *T, data []byte) error { return v.UnmarshalJSON(data) },
		unmarshalBin:  func(v *T, data []byte) error { return v.UnmarshalBinary(data) },
		others:        othersN128,
	}
}

var modes = []numeric.RoundMode{
	numeric.RoundTowards, numeric.RoundAway, numeric.RoundHalfDown, numeric.RoundHalfUp,
	numeric.RoundHalfEven, numeric.RoundCeiling, numeric.RoundFloor,
}

var modeNames = []string{"towards", "away", "half_down", "half_up", "half_even", "ceiling", "floor"}

func digits(r *rand.Rand, n int) string {
	var b strings.Builder
	for range n {
		b.WriteByte(byte('0' + r.Intn(10)))
	}
	return b.String()
}

// plain returns the text of a random number with no marks: mostly one the
// kind holds exactly, of every size from a small integer to the whole range.
func (k dkind[T]) plain(r *rand.Rand) string {
	sign := ""
	if r.Intn(5) < 2 {
		sign = "-"
	}
	switch c := r.Intn(100); {
	case c < 14:
		return sign + strconv.Itoa(r.Intn(1001))
	case c < 28:
		return sign + digits(r, 1+r.Intn(4)) + "." + digits(r, 1+r.Intn(4))
	case c < 36:
		// Round numbers and powers of ten, which divide exactly.
		return sign + strconv.Itoa(1+r.Intn(9)) + strings.Repeat("0", r.Intn(k.whole))
	case c < 42:
		return sign + "0." + strings.Repeat("0", r.Intn(k.places)) + strconv.Itoa(1+r.Intn(9))
	case c < 50:
		// Around half the digits, so that products stay in range.
		return sign + digits(r, 1+r.Intn(k.whole/2)) + "." + digits(r, 1+r.Intn(k.places/2))
	case c < 80:
		return sign + digits(r, 1+r.Intn(k.whole)) + "." + digits(r, r.Intn(k.places+1))
	case c < 88:
		// The top of the range.
		return sign + strings.Repeat("9", r.Intn(k.whole/2)) + digits(r, k.whole) + "." + digits(r, r.Intn(k.places+1))
	case c < 94:
		// The bottom of the range.
		return sign + "0." + strings.Repeat("0", k.places-1-r.Intn(3)) + digits(r, 1+r.Intn(3))
	case c < 97:
		// Too many decimal places.
		return sign + digits(r, 1+r.Intn(6)) + "." + digits(r, k.places+1+r.Intn(4))
	default:
		// Too many digits.
		return sign + strconv.Itoa(1+r.Intn(9)) + digits(r, k.whole+r.Intn(3)) + "." + digits(r, r.Intn(4))
	}
}

// random returns a random value: usually an exact number, sometimes one
// with a mark, an overflow or NaN.
func (k dkind[T]) random(r *rand.Rand) T {
	s := k.plain(r)
	switch c := r.Intn(100); {
	case c < 78:
	case c < 86:
		s = "~" + s
	case c < 92:
		s = "~~" + s
	case c < 94:
		s = "<" + s
	case c < 96:
		s = "~<" + s
	case c < 97:
		s = "~~<" + s
	case c < 98:
		s = "~" + strings.TrimPrefix(s, "-")[:1] // a truncated small integer, zero included
	default:
		s = "NaN"
	}
	v, err := k.fromStr(s)
	must(err)
	return v
}

// exact returns a random exact number.
func (k dkind[T]) exact(r *rand.Rand) T {
	for {
		v, err := k.fromStr(k.plain(r))
		must(err)
		if v.IsExact() {
			return v
		}
	}
}

// decErrKind names the error a decimal reader returned.
func decErrKind(err error) string {
	for _, e := range []struct {
		err  error
		name string
	}{
		{numeric.ErrMultipleUnderflowSymbols, "multiple_underflow"},
		{numeric.ErrMultipleOverflowSymbols, "multiple_overflow"},
		{numeric.ErrMultipleMinusSigns, "multiple_minus"},
		{numeric.ErrMultiplePlusSigns, "multiple_plus"},
		{numeric.ErrInvalidDecimalPoint, "decimal_point"},
		{numeric.ErrMultipleExponents, "multiple_exponents"},
		{numeric.ErrMultipleExponentSigns, "multiple_exponent_signs"},
		{numeric.ErrNoExponentValue, "no_exponent"},
		{numeric.ErrNoDigitsInInput, "no_digits"},
		{numeric.ErrInvalidCharacter, "invalid_character"},
		{numeric.ErrIntegerOutOfRange, "out_of_range"},
		{numeric.ErrFloatOutOfRange, "float_out_of_range"},
		{numeric.ErrInvalidBinary, "invalid_binary"},
		{numeric.ErrNotExact, "not_exact"},
	} {
		if errors.Is(err, e.err) {
			return e.name
		}
	}
	return "other"
}

// result writes what a decimal reader returned: the value, or the kind of
// error.
func result[T decimal[T]](v T, err error) string {
	if err != nil {
		return "err=" + decErrKind(err)
	}
	return "out=" + bin(v)
}

func bit(b bool) byte {
	if b {
		return '1'
	}
	return '0'
}

func writeDecimals[T decimal[T]](dir, commit string, k dkind[T]) error {
	f, err := os.Create(filepath.Join(dir, k.name+".tsv"))
	if err != nil {
		return err
	}
	defer f.Close()
	w := bufio.NewWriter(f)
	defer w.Flush()

	fmt.Fprintf(w, "# Golden vectors for %s, written by tests/golden/gen. Do not edit.\n", k.name)
	fmt.Fprintf(w, "# Source: github.com/nehemming/numeric at %s\n", commit)
	fmt.Fprintf(w, "# Operands are text. Results are the binary form in hexadecimal.\n")
	line := func(kind string, fields ...string) {
		fmt.Fprintln(w, kind+"\t"+strings.Join(fields, "\t"))
	}
	r := rand.New(rand.NewSource(k.seed))
	str := func(s string) T {
		v, err := k.fromStr(s)
		must(err)
		return v
	}
	nines := strings.Repeat("9", k.whole)
	max := nines + "." + strings.Repeat("9", k.places)
	tiny := "0." + strings.Repeat("0", k.places-1) + "1"

	// Values: every form a value is written in, and what is read from it.
	fixedValues := []string{
		"0", "1", "-1", "0.5", "-0.5", "42", "1.5", "-2.25", "100", "0.001",
		max, "-" + max, tiny, "-" + tiny, nines, "1" + strings.Repeat("0", k.whole-1),
		"NaN", "<1", "-<1", "~<1", "~-<1", "~~<1", "~~-<1",
		"~0", "~-0", "~~0", "~~-0", "~1", "~-1", "~~1", "~~-1", "~0.5", "~~-0.5",
		"~" + max, "~~-" + max, "~" + tiny,
		"9223372036854775807", "-9223372036854775808", "9223372036854775808", "-9223372036854775809",
		"18446744073709551615", "18446744073709551616",
		"170141183460469231731687303715884105727", "-170141183460469231731687303715884105728",
		"170141183460469231731687303715884105728", "340282366920938463463374607431768211455",
		"340282366920938463463374607431768211456",
		"57896044618658097711785492504343953926634992332820282019728792003956564819967",
		"-57896044618658097711785492504343953926634992332820282019728792003956564819968",
		"115792089237316195423570985008687907853269984665640564039457584007913129639935",
		"115792089237316195423570985008687907853269984665640564039457584007913129639936",
		"9007199254740993", "0.1", "0.30000000000000004", "123456789.123456789",
	}
	var values []T
	for _, s := range fixedValues {
		values = append(values, str(s))
	}
	for range 400 {
		values = append(values, k.random(r))
	}
	for _, x := range values {
		raw, _ := x.MarshalJSON()
		std, _ := json.Marshal(x)
		fields := []string{
			"text=" + x.String(),
			"bin=" + bin(x),
			"json=" + string(raw),
			"json_std=" + string(std),
		}
		if k.message != nil {
			wire, err := proto.MarshalOptions{Deterministic: true}.Marshal(k.message(x))
			if err != nil {
				return err
			}
			fields = append(fields, "proto="+hex.EncodeToString(wire))
		}
		i64, okI := x.Int64()
		i128, okI128 := x.I128()
		u128, okU128 := x.U128()
		i256, okI256 := x.I256()
		u256, okU256 := x.U256()
		places := r.Intn(k.places + 4)
		fields = append(fields,
			"is="+string([]byte{
				bit(x.IsNaN()), bit(x.HasOverflow()), bit(x.HasUnderflow()), bit(x.IsTruncated()),
				bit(x.IsApproximate()), bit(x.IsExact()), bit(x.IsZero()), bit(x.IsNegative()),
				bit(x.IsPositive()), bit(x.IsInteger()),
			}),
			fmt.Sprintf("sign=%d", x.Sign()),
			fmt.Sprintf("precision=%d", x.Precision()),
			fmt.Sprintf("scale=%d", x.Scale()),
			fmt.Sprintf("i64=%d,%t", i64, okI),
			fmt.Sprintf("int=%d", x.Int()),
			fmt.Sprintf("f64=%016x", math.Float64bits(x.Float64())),
			"i128="+flagged(i128, okI128),
			"u128="+flagged(u128, okU128),
			"i256="+flagged(i256, okI256),
			"u256="+flagged(u256, okU256),
			"fixed0="+x.StringFixed(0),
			"fixed2="+x.StringFixed(2),
			fmt.Sprintf("fixed=%d,%s", places, x.StringFixed(places)),
			"neg="+bin(x.Neg()),
			"abs="+bin(x.Abs()),
			"as_exact="+bin(x.AsExact()),
			"floor="+bin(x.Floor()),
			"ceil="+bin(x.Ceil()),
		)
		fields = append(fields, k.others(x)...)
		line("value", fields...)
	}

	// Operations on pairs.
	pair := func() (T, T) {
		x, y := k.random(r), k.random(r)
		switch r.Intn(12) {
		case 0:
			y = x
		case 1:
			y = x.Neg()
		case 2:
			y = str(strconv.Itoa(r.Intn(7) - 3))
		case 3:
			x, y = k.exact(r), k.exact(r)
		case 4:
			// A short divisor.
			y = str(strconv.Itoa(1 + r.Intn(999)))
		}
		return x, y
	}
	for range 1500 {
		x, y := pair()
		q, rem := x.DivRem(y)
		line("op",
			"a="+x.String(),
			"b="+y.String(),
			"add="+bin(x.Add(y)),
			"sub="+bin(x.Sub(y)),
			"mul="+bin(x.Mul(y)),
			"div="+bin(x.Div(y)),
			"div_rem="+bin(q)+","+bin(rem),
			"rem="+bin(x.Mod(y)),
			fmt.Sprintf("cmp=%d", x.Cmp(y)),
			"rel="+string([]byte{
				bit(x.IsEqual(y)), bit(x.IsLessThan(y)), bit(x.IsLessThanEqual(y)),
				bit(x.IsGreaterThan(y)), bit(x.IsGreaterEqual(y)),
			}),
			"min="+bin(x.Min(y)),
			"max="+bin(x.Max(y)),
		)
	}

	// Rounding.
	for range 1200 {
		x := k.random(r)
		m := r.Intn(len(modes))
		places := r.Intn(k.places+k.whole+6) - k.whole - 3
		if r.Intn(3) == 0 {
			places = r.Intn(6)
		}
		sig := r.Intn(k.places+k.whole+4) - 1
		q := k.random(r)
		switch r.Intn(4) {
		case 0:
			q = str([]string{"0.01", "0.05", "0.25", "0.5", "1", "5", "10", "0.125", "3", "0.3"}[r.Intn(10)])
		case 1:
			q = k.exact(r)
		}
		line("round",
			"a="+x.String(),
			"mode="+modeNames[m],
			fmt.Sprintf("places=%d", places),
			"round="+bin(x.Round(places, modes[m])),
			"trunc="+bin(x.Truncate(places)),
			fmt.Sprintf("digits=%d", sig),
			"significant="+bin(x.RoundSignificant(sig, modes[m])),
			"quantum="+q.String(),
			"quantize="+bin(x.Quantize(q, modes[m])),
		)
	}

	// Powers.
	for range 600 {
		x := k.random(r)
		e := r.Intn(41) - 20
		switch r.Intn(6) {
		case 0:
			// A base near one, which a large power keeps in range.
			x = str("1." + strings.Repeat("0", r.Intn(4)) + digits(r, 1+r.Intn(4)))
			e = r.Intn(2001) - 1000
		case 1:
			x = str("0.9" + digits(r, 1+r.Intn(k.places-1)))
			e = r.Intn(401) - 200
		case 2:
			x = str(strconv.Itoa(r.Intn(41) - 20))
		case 3:
			x = str(strconv.Itoa(r.Intn(21)-10) + "." + digits(r, 1+r.Intn(3)))
		case 4:
			e = r.Intn(7) - 3
		}
		line("pow", "a="+x.String(), fmt.Sprintf("exp=%d", e), "pow="+bin(x.Pow(e)))
	}

	// Text: what is read, and what is refused and why.
	texts := []string{
		"", " ", "\t\n", "NaN", " NaN ", "nan", "NAN", "NaN1", "-NaN", "+", "-", "~", "<", "~~", "~~~1", "~~~",
		"<<1", "--1", "++1", "+-1", "-+1", "~-~1", "~<~1", "-~1", "<-1", "<~1", "+~1", "~+1", "~~+<1", "~<~<1",
		"0", "+0", "-0", "-0.0", "~0", "~-0.000", "00012", "-00012.5000", ".5", "-.5", "5.", "-5.", ".", "-.", "+.",
		"1.2.3", "1..2", "1.2e3.4", "1e", "1e+", "1e-", "e5", ".e5", "1ee5", "1e5e5", "1e+-5", "1e--5", "1e++5",
		"1e5", "1E5", "1e+5", "1e-5", "12.5e3", "12.5e-3", "-1.25e2", "1e0", "1e-0", "1e00017", "0e99999999999999999999",
		"1e99999999999999999999", "1e-99999999999999999999", "0.0e-99999999999999999999",
		"1e" + strconv.Itoa(k.whole-1), "1e" + strconv.Itoa(k.whole), "9e" + strconv.Itoa(k.whole-1),
		"1e-" + strconv.Itoa(k.places), "1e-" + strconv.Itoa(k.places+1), "5e-" + strconv.Itoa(k.places+1),
		"0." + strings.Repeat("0", k.places) + "0", "0." + strings.Repeat("0", k.places) + "1",
		max, max + "0", max + "9", max + "1", "1" + nines, "-1" + nines, "0" + nines + ".5",
		strings.Repeat("0", 50) + "7." + strings.Repeat("0", 200), strings.Repeat("9", 200), "0." + strings.Repeat("9", 200),
		" 7 ", "\t7\n", "\r\n7.5\r\n", "\v7\f", "7 5", "1_000", "1,000", "0x10", "1a", "a1", "１２", "1.5f", "1/2", "Inf", "+Inf",
		"-Infinity", "infinity", "1 e5", "1e 5", "- 1", "~ 1", "~1.5", "~~1.5", "<1.5", "-<1.5", "~-<0", "<0", "~<0", "~~0.0",
		"<" + max, "-<" + max, "~<" + max, "~-<" + max, "~~<" + max, "~~" + max, "\x00", "1\x00", "\xff", "1.5\xc3\xa9",
	}
	for range 300 {
		s := k.plain(r)
		switch r.Intn(8) {
		case 0:
			s += "e" + strconv.Itoa(r.Intn(2*k.whole)-k.whole)
		case 1:
			s = []string{"~", "~~", "<", "~<", "+", " "}[r.Intn(6)] + s
		case 2:
			// One character damaged.
			b := []byte(s)
			b[r.Intn(len(b))] = "x.-+e ~<"[r.Intn(8)]
			s = string(b)
		}
		texts = append(texts, s)
	}
	for _, s := range texts {
		v, err := k.fromStr(s)
		strict, strictErr := k.parse(s)
		lenient := result(v, err)
		line("parse", "in="+hex.EncodeToString([]byte(s)), lenient, "strict_"+result(strict, strictErr))
	}

	// Floats.
	floats := []float64{
		// Half way between two shortest decimals: the lower is taken if it
		// is even.
		1125899906842624.25, 1125899906842624.75, 1125899906842625.25, -1125899906842625.75,
		562949953421312.25, 562949953421313.75, 140737488355328.125, 140737488355328.375,
		1545881636060554.25, 0.25, 0.125, 2.5, 4503599627370496.5, 4503599627370497.5,
		0, math.Copysign(0, -1), 1, -1, 0.5, 0.1, 0.2, 0.3, 1.0 / 3, 2.0 / 3, 1e-7, 123456.789, 1e15, 1e16, 1e17, 1e18, 1e19,
		9007199254740991, 9007199254740992, 9007199254740993, 1e22, 1e23, 1e35, 1e36, 1e37, 1e71, 1e72, 1e73, 1e-18, 1e-19,
		1e-36, 1e-37, 1e-72, 1e-73, 5e-324, math.SmallestNonzeroFloat64, math.MaxFloat64, -math.MaxFloat64,
		math.Inf(1), math.Inf(-1), math.NaN(), math.Pi, -math.E, 0.30000000000000004, 999999999999999999, 1e18 - 200,
	}
	for range 300 {
		switch r.Intn(4) {
		case 0:
			floats = append(floats, math.Float64frombits(r.Uint64()))
		case 1:
			floats = append(floats, (r.Float64()-0.5)*math.Pow(10, float64(r.Intn(2*k.whole)-k.whole)))
		case 2:
			floats = append(floats, float64(r.Intn(2000001)-1000000)/float64([]int{1, 10, 100, 1000, 8}[r.Intn(5)]))
		default:
			floats = append(floats, r.NormFloat64()*1000)
		}
	}
	for _, v := range floats {
		line("float", fmt.Sprintf("in=%016x", math.Float64bits(v)), "out="+bin(k.fromFloat(v)))
	}

	// Native integers.
	for _, v := range []int64{0, 1, -1, 42, math.MaxInt64, math.MinInt64, math.MaxInt32, 999999999999999999, 1000000000000000000, -999999999999999999, -1000000000000000000} {
		line("int", fmt.Sprintf("in=%d", v), "out="+bin(k.fromInt(v)))
	}
	for range 60 {
		v := int64(r.Uint64()) >> uint(r.Intn(64))
		line("int", fmt.Sprintf("in=%d", v), "out="+bin(k.fromInt(v)))
	}

	// Wide integers, as the text of the integer and the decimal it gives.
	for _, x := range values {
		if v, ok := x.I128(); ok {
			line("from_i128", "in="+v.String(), "out="+bin(k.fromI128(v)))
		}
		if v, ok := x.U128(); ok {
			line("from_u128", "in="+v.String(), "out="+bin(k.fromU128(v)))
		}
		if v, ok := x.I256(); ok {
			line("from_i256", "in="+v.String(), "out="+bin(k.fromI256(v)))
		}
		if v, ok := x.U256(); ok {
			line("from_u256", "in="+v.String(), "out="+bin(k.fromU256(v)))
		}
	}
	for _, s := range []string{
		"170141183460469231731687303715884105727", "-170141183460469231731687303715884105728",
		"57896044618658097711785492504343953926634992332820282019728792003956564819967",
		"-57896044618658097711785492504343953926634992332820282019728792003956564819968",
		"1" + strings.Repeat("0", 36), "-1" + strings.Repeat("0", 36), strings.Repeat("9", 36), "1" + strings.Repeat("0", 18), strings.Repeat("9", 18),
		"1" + strings.Repeat("0", 72), strings.Repeat("9", 72), "-" + strings.Repeat("9", 72),
	} {
		if v, err := numeric.I128FromString(s); err == nil {
			line("from_i128", "in="+v.String(), "out="+bin(k.fromI128(v)))
		}
		if v, err := numeric.I256FromString(s); err == nil {
			line("from_i256", "in="+v.String(), "out="+bin(k.fromI256(v)))
		}
		if v, err := numeric.U128FromString(s); err == nil {
			line("from_u128", "in="+v.String(), "out="+bin(k.fromU128(v)))
		}
		if v, err := numeric.U256FromString(s); err == nil {
			line("from_u256", "in="+v.String(), "out="+bin(k.fromU256(v)))
		}
	}
	for _, s := range []string{"340282366920938463463374607431768211455", "115792089237316195423570985008687907853269984665640564039457584007913129639935"} {
		if v, err := numeric.U128FromString(s); err == nil {
			line("from_u128", "in="+v.String(), "out="+bin(k.fromU128(v)))
		}
		if v, err := numeric.U256FromString(s); err == nil {
			line("from_u256", "in="+v.String(), "out="+bin(k.fromU256(v)))
		}
	}

	// JSON: what is read, and what is refused.
	jsons := []string{
		`"1.5"`, `"-1.5"`, `1.5`, `-1.5`, `0`, `-0`, `1`, `12345678901234567890`, `-12345678901234567890`, `1e3`, `1E3`,
		`1.5e-3`, `0.1`, `0.30000000000000004`, `123456789.123456789`, `1.000000000000000001`, `"NaN"`, `""`, `" 7 "`, `"~1.5"`,
		`"~~1.5"`, `"<1"`, `"\u003c1"`, `"-\u003c1"`, `"~\u003c1"`, `"1\u0030"`, `"\u0031.5"`, `"1\n"`, `"\t1"`, `"1\/2"`,
		`"1\"`, `"\u00e9"`, `"\u12"`, `"\x"`, `"1.5`, `1.5"`, `null`, `true`, `false`, `[]`, `{}`, `[1]`, `{"a":1}`, ``, ` 1`,
		`1 `, `"abc"`, `abc`, `NaN`, `"1e5"`, `"+7"`, `+7`, `.5`, `5.`, `01`, `"01"`, `1.`, `"<` + max + `"`,
		`"` + max + `"`, max, `"-` + max + `"`, `-` + max, `"` + tiny + `"`, tiny, `1e400`, `"1e400"`, `-1e-400`,
	}
	for range 80 {
		s := k.random(r).String()
		if r.Intn(2) == 0 {
			s = `"` + s + `"`
		}
		jsons = append(jsons, s)
	}
	for _, s := range jsons {
		var v T
		err := k.unmarshalJSON(&v, []byte(s))
		line("json_in", "in="+hex.EncodeToString([]byte(s)), result(v, err))
	}

	// Binary: what is read, and what is refused.
	size := len(must2(values[0].MarshalBinary()))
	var bins [][]byte
	for _, n := range []int{0, 1, 8, 15, 16, 17, 23, 24, 25, 31, 32, 33, 47, 48, 49, 63, 64, 65} {
		bins = append(bins, make([]byte, n))
	}
	for range 300 {
		b := must2(k.random(r).MarshalBinary())
		switch r.Intn(4) {
		case 0:
			// One bit flipped.
			at := r.Intn(len(b) * 8)
			b[at/8] ^= 1 << (at % 8)
		case 1:
			// One byte replaced.
			b[r.Intn(len(b))] = byte(r.Intn(256))
		case 2:
			// A flag bit set.
			at := r.Intn(len(b)/4) * 4
			b[at] |= 0x80 >> r.Intn(4)
		default:
			r.Read(b)
			if r.Intn(2) == 0 {
				for i := 0; i < len(b); i += 4 {
					b[i] &= 0x3f
				}
			}
		}
		bins = append(bins, b)
	}
	for _, b := range bins {
		if len(b) == size {
			var v T
			err := k.unmarshalBin(&v, b)
			line("bin_in", "in="+hex.EncodeToString(b), result(v, err))
		} else {
			var v T
			err := k.unmarshalBin(&v, b)
			if err == nil {
				return fmt.Errorf("%s: %d bytes read as a value", k.name, len(b))
			}
			line("bin_in", "in="+hex.EncodeToString(b), result(v, err))
		}
	}

	// Messages: the value bytes a message may carry, which include the
	// binary forms of the other decimal types.
	if k.read != nil {
		var msgs [][]byte
		msgs = append(msgs, bins...)
		for range 150 {
			text := k.plain(r)
			if r.Intn(4) == 0 {
				text = k.random(r).String()
			}
			if k.foreign != nil {
				msgs = append(msgs, k.foreign(r, text)...)
				continue
			}
			msgs = append(msgs, foreignBinary(r, text)...)
		}
		for _, b := range msgs {
			v, err := k.read(b)
			line("message", "value="+hex.EncodeToString(b), result(v, err))
		}
	}

	// Sums and means.
	for range 250 {
		n := r.Intn(9)
		vals := make([]T, n)
		texts := make([]string, n)
		exact := r.Intn(3) != 0
		for i := range vals {
			if exact {
				vals[i] = k.exact(r)
			} else {
				vals[i] = k.random(r)
			}
			if r.Intn(6) == 0 && i > 0 {
				vals[i] = vals[r.Intn(i)].Neg()
			}
			texts[i] = vals[i].String()
		}
		line("sum", "in="+strings.Join(texts, ","), "sum="+bin(k.sum(vals...)), "avg="+bin(k.avg(vals...)))
	}
	top := str(max)
	for _, vals := range [][]T{
		{top, str("1"), str("-1")}, {top, top, top.Neg()}, {top, top}, {top.Neg(), top.Neg(), top},
		{top, str(tiny)}, {top, top, top, top, top, top, top, top, top}, {str("<1"), str("-<1")},
		{str("~1"), str("~-1")}, {str("NaN"), str("1")}, {str("<1"), str("1")}, {str("~<1"), top.Neg()},
	} {
		texts := make([]string, len(vals))
		for i := range vals {
			texts[i] = vals[i].String()
		}
		line("sum", "in="+strings.Join(texts, ","), "sum="+bin(k.sum(vals...)), "avg="+bin(k.avg(vals...)))
	}

	// Bands: items as price:quantity.
	for range 200 {
		n := r.Intn(30)
		items := make([]level[T], n)
		texts := make([]string, n)
		base := float64(r.Intn(1000))
		order := r.Intn(4) // ascending, descending, and twice in no order
		for i := range items {
			var p T
			switch {
			case r.Intn(25) == 0:
				p = k.random(r)
			case order == 0:
				base += float64(r.Intn(40)) / 100
				p = str(strconv.FormatFloat(base, 'f', 2, 64))
			case order == 1:
				base -= float64(r.Intn(40)) / 100
				p = str(strconv.FormatFloat(base, 'f', 2, 64))
			default:
				p = str(strconv.FormatFloat(base+float64(r.Intn(400)-200)/100, 'f', 2, 64))
			}
			if r.Intn(30) == 0 {
				p = p.Div(str("3"))
			}
			items[i] = level[T]{p, str(strconv.Itoa(1 + r.Intn(100)))}
			texts[i] = p.String() + ":" + items[i].qty.String()
		}
		step := str([]string{"0.1", "0.05", "0.25", "1", "0.3", "5", "0.01", "0", "NaN", "~0.1", "-0.5", "100"}[r.Intn(12)])
		m := r.Intn(len(modes))
		out := k.band(nil, items, step, modes[m])
		outs := make([]string, len(out))
		for i := range out {
			outs[i] = bin(out[i].price) + ":" + out[i].qty.String()
		}
		line("band", "in="+strings.Join(texts, ","), "step="+step.String(), "mode="+modeNames[m], "out="+strings.Join(outs, ","))
	}
	return nil
}

func must2[T any](v T, err error) T {
	must(err)
	return v
}
