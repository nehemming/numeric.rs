// Command numericgolden writes the golden vectors the Rust crate is tested
// against: values, the results of operations on them, and what is read from
// text, floats, JSON and protocol buffer messages, all as the Go module
// github.com/nehemming/numeric gives them.
//
// Each file is lines of tab-separated fields. The first field is the kind of
// record and the rest are name=value pairs. Lines starting with '#' are
// comments. A result with a range flag is written "value,true" or
// "value,false", the flag being Go's ok: true where the result fits.
package main

import (
	"bufio"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"math"
	"math/big"
	"math/rand"
	"os"
	"path/filepath"
	"strings"

	"github.com/nehemming/numeric"
	"github.com/nehemming/numeric/encoding/nproto"
	"google.golang.org/protobuf/proto"
)

func main() {
	out := flag.String("out", "..", "directory to write the vectors to")
	commit := flag.String("commit", "unknown", "commit of the Go module the vectors come from")
	flag.Parse()

	must(writeIntegers(*out, *commit, i128Kind()))
	must(writeIntegers(*out, *commit, u128Kind()))
	must(writeIntegers(*out, *commit, i256Kind()))
	must(writeIntegers(*out, *commit, u256Kind()))
	must(writeDecimals(*out, *commit, n128Kind()))
	must(writeDecimals(*out, *commit, n192Kind()))
	must(writeDecimals(*out, *commit, n256Kind()))
	must(writeDecimals(*out, *commit, n384Kind()))
	must(writeDecimals(*out, *commit, n512Kind()))
	must(writeGoogle(*out, *commit))
}

func must(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// integer is what the integer types have in common.
type integer[T any] interface {
	comparable
	Add(T) (T, bool)
	Sub(T) (T, bool)
	Mul(T) (T, bool)
	WrappingAdd(T) T
	WrappingSub(T) T
	WrappingMul(T) T
	DivRem(T) (T, T, bool)
	Div(T) (T, bool)
	Mod(T) (T, bool)
	Neg() (T, bool)
	WrappingNeg() T
	Abs() (T, bool)
	Pow(uint) (T, bool)
	And(T) T
	Or(T) T
	Xor(T) T
	Not() T
	Lsh(uint) T
	Rsh(uint) T
	Bit(uint) uint
	BitLen() int
	TrailingZeros() int
	Cmp(T) int
	Min(T) T
	Max(T) T
	Sign() int
	Int64() (int64, bool)
	Uint64() (uint64, bool)
	Float64() float64
	String() string
	MarshalBinary() ([]byte, error)
	MarshalJSON() ([]byte, error)
}

// kind is one integer type: its shape and the functions of its package.
type kind[T integer[T]] struct {
	name      string
	bits      int
	signed    bool
	seed      int64
	one       T
	fromBig   func(*big.Int) (T, bool)
	fromStr   func(string) (T, error)
	fromFloat func(float64) (T, bool)
	sum       func(...T) (T, bool)
	message   func(T) proto.Message
	read      func([]byte) (T, error) // a message with these bytes as its value
	unmarshal func(*T, []byte) error  // UnmarshalJSON
}

func i128Kind() kind[numeric.I128] {
	return kind[numeric.I128]{
		name: "i128", bits: 128, signed: true, seed: 128,
		one:       numeric.I128One(),
		fromBig:   numeric.I128FromBig,
		fromStr:   numeric.I128FromString,
		fromFloat: numeric.I128FromFloat64,
		sum:       numeric.I128Sum,
		message:   func(v numeric.I128) proto.Message { return nproto.NewI128(v) },
		read:      func(b []byte) (numeric.I128, error) { return (&nproto.I128{Value: b}).AsI128() },
		unmarshal: func(v *numeric.I128, data []byte) error { return v.UnmarshalJSON(data) },
	}
}

func u128Kind() kind[numeric.U128] {
	return kind[numeric.U128]{
		name: "u128", bits: 128, signed: false, seed: 129,
		one:       numeric.U128One(),
		fromBig:   numeric.U128FromBig,
		fromStr:   numeric.U128FromString,
		fromFloat: numeric.U128FromFloat64,
		sum:       numeric.U128Sum,
		message:   func(v numeric.U128) proto.Message { return nproto.NewU128(v) },
		read:      func(b []byte) (numeric.U128, error) { return (&nproto.U128{Value: b}).AsU128() },
		unmarshal: func(v *numeric.U128, data []byte) error { return v.UnmarshalJSON(data) },
	}
}

func i256Kind() kind[numeric.I256] {
	return kind[numeric.I256]{
		name: "i256", bits: 256, signed: true, seed: 256,
		one:       numeric.I256One(),
		fromBig:   numeric.I256FromBig,
		fromStr:   numeric.I256FromString,
		fromFloat: numeric.I256FromFloat64,
		sum:       numeric.I256Sum,
		message:   func(v numeric.I256) proto.Message { return nproto.NewI256(v) },
		read:      func(b []byte) (numeric.I256, error) { return (&nproto.I256{Value: b}).AsI256() },
		unmarshal: func(v *numeric.I256, data []byte) error { return v.UnmarshalJSON(data) },
	}
}

func u256Kind() kind[numeric.U256] {
	return kind[numeric.U256]{
		name: "u256", bits: 256, signed: false, seed: 257,
		one:       numeric.U256One(),
		fromBig:   numeric.U256FromBig,
		fromStr:   numeric.U256FromString,
		fromFloat: numeric.U256FromFloat64,
		sum:       numeric.U256Sum,
		message:   func(v numeric.U256) proto.Message { return nproto.NewU256(v) },
		read:      func(b []byte) (numeric.U256, error) { return (&nproto.U256{Value: b}).AsU256() },
		unmarshal: func(v *numeric.U256, data []byte) error { return v.UnmarshalJSON(data) },
	}
}

// limits returns the smallest and largest value of the kind, and two to the
// power of its size.
func (k kind[T]) limits() (lo, hi, modulus *big.Int) {
	modulus = new(big.Int).Lsh(big.NewInt(1), uint(k.bits))
	if !k.signed {
		return big.NewInt(0), new(big.Int).Sub(modulus, big.NewInt(1)), modulus
	}
	half := new(big.Int).Rsh(modulus, 1)
	return new(big.Int).Neg(half), new(big.Int).Sub(half, big.NewInt(1)), modulus
}

// wrap returns v reduced into the range of the kind.
func (k kind[T]) wrap(v *big.Int) *big.Int {
	_, hi, modulus := k.limits()
	w := new(big.Int).Mod(v, modulus)
	if w.Cmp(hi) > 0 {
		w.Sub(w, modulus)
	}
	return w
}

// random returns a value in range, of a random length in bits, with the
// values at the edges turning up often.
func (k kind[T]) random(r *rand.Rand) *big.Int {
	lo, hi, _ := k.limits()
	switch r.Intn(24) {
	case 0:
		return hi
	case 1:
		return lo
	case 2:
		return k.wrap(big.NewInt(int64(r.Intn(5) - 2)))
	case 3:
		return k.wrap(new(big.Int).Add(hi, big.NewInt(int64(r.Intn(5)-2))))
	}
	words := make([]big.Word, (k.bits+63)/64)
	for i := range words {
		w := r.Uint64()
		switch r.Intn(6) {
		case 0:
			w = 0
		case 1:
			w = math.MaxUint64
		}
		words[i] = big.Word(w)
	}
	v := new(big.Int).SetBits(words)
	v.Rsh(v, uint(r.Intn(k.bits+1)))
	if k.signed && r.Intn(2) == 0 {
		v.Neg(v)
	}
	return k.wrap(v)
}

func (k kind[T]) from(v *big.Int) T {
	x, ok := k.fromBig(v)
	if !ok {
		panic(fmt.Sprintf("%s: %s is out of range", k.name, v))
	}
	return x
}

// flagged writes a result and its range flag.
func flagged[T fmt.Stringer](v T, ok bool) string { return fmt.Sprintf("%s,%t", v, ok) }

// errKind names the error a reader returned.
func errKind(err error) string {
	switch {
	case errors.Is(err, numeric.ErrNoDigitsInInput):
		return "no_digits"
	case errors.Is(err, numeric.ErrInvalidCharacter):
		return "invalid_character"
	case errors.Is(err, numeric.ErrIntegerOutOfRange):
		return "out_of_range"
	case errors.Is(err, numeric.ErrInvalidBinary):
		return "invalid_binary"
	}
	return "other"
}

// outcome writes what a reader returned: the value, or the kind of error.
func outcome[T fmt.Stringer](v T, err error) string {
	if err != nil {
		return "err=" + errKind(err)
	}
	return "out=" + v.String()
}

func writeIntegers[T integer[T]](dir, commit string, k kind[T]) error {
	f, err := os.Create(filepath.Join(dir, k.name+".tsv"))
	if err != nil {
		return err
	}
	defer f.Close()
	w := bufio.NewWriter(f)
	defer w.Flush()

	fmt.Fprintf(w, "# Golden vectors for %s, written by tests/golden/gen. Do not edit.\n", k.name)
	fmt.Fprintf(w, "# Source: github.com/nehemming/numeric at %s\n", commit)
	line := func(kind string, fields ...string) {
		fmt.Fprintln(w, kind+"\t"+strings.Join(fields, "\t"))
	}
	r := rand.New(rand.NewSource(k.seed))
	lo, hi, modulus := k.limits()

	// Values: every form a value is written in.
	values := []*big.Int{big.NewInt(0), big.NewInt(1), big.NewInt(42), lo, hi, new(big.Int).Rsh(hi, 1)}
	if k.signed {
		values = append(values, big.NewInt(-1), big.NewInt(-42), new(big.Int).Add(lo, big.NewInt(1)))
	}
	for range 250 {
		values = append(values, k.random(r))
	}
	for _, bv := range values {
		x := k.from(bv)
		bin, _ := x.MarshalBinary()
		js, _ := json.Marshal(x)
		wire, err := proto.MarshalOptions{Deterministic: true}.Marshal(k.message(x))
		if err != nil {
			return err
		}
		i64, okI := x.Int64()
		u64, okU := x.Uint64()
		bit := uint(r.Intn(k.bits + 10))
		line("value",
			"text="+x.String(),
			"bin="+hex.EncodeToString(bin),
			"json="+string(js),
			"proto="+hex.EncodeToString(wire),
			"hex="+fmt.Sprintf("%x", x),
			"upper_hex="+fmt.Sprintf("%X", x),
			fmt.Sprintf("i64=%d,%t", i64, okI),
			fmt.Sprintf("u64=%d,%t", u64, okU),
			fmt.Sprintf("f64=%016x", math.Float64bits(x.Float64())),
			fmt.Sprintf("bit_len=%d", x.BitLen()),
			fmt.Sprintf("trailing_zeros=%d", x.TrailingZeros()),
			fmt.Sprintf("sign=%d", x.Sign()),
			fmt.Sprintf("bit=%d,%d", bit, x.Bit(bit)),
		)
	}

	// Operations on pairs.
	for range 250 {
		x, y := k.from(k.random(r)), k.from(k.random(r))
		if r.Intn(8) == 0 {
			y = k.from(k.wrap(big.NewInt(int64(r.Intn(7) - 3))))
		}
		n := uint(r.Intn(k.bits + 70))
		e := uint(r.Intn(70))
		base := x
		if r.Intn(2) == 0 {
			base = k.from(k.wrap(big.NewInt(int64(r.Intn(21)))))
			if k.signed && r.Intn(2) == 0 {
				base, _ = base.Neg()
			}
		}
		sum, okSum := x.Add(y)
		diff, okDiff := x.Sub(y)
		product, okProduct := x.Mul(y)
		q, m, okDivRem := x.DivRem(y)
		quo, okQuo := x.Div(y)
		mod, okMod := x.Mod(y)
		neg, okNeg := x.Neg()
		abs, okAbs := x.Abs()
		pow, okPow := base.Pow(e)
		total, okTotal := k.sum(x, y, x)
		line("op",
			"a="+x.String(),
			"b="+y.String(),
			"add="+flagged(sum, okSum),
			"sub="+flagged(diff, okDiff),
			"mul="+flagged(product, okProduct),
			"wrapping_add="+x.WrappingAdd(y).String(),
			"wrapping_sub="+x.WrappingSub(y).String(),
			"wrapping_mul="+x.WrappingMul(y).String(),
			fmt.Sprintf("div_rem=%s,%s,%t", q, m, okDivRem),
			"div="+flagged(quo, okQuo),
			"rem="+flagged(mod, okMod),
			"neg="+flagged(neg, okNeg),
			"wrapping_neg="+x.WrappingNeg().String(),
			"abs="+flagged(abs, okAbs),
			fmt.Sprintf("cmp=%d", x.Cmp(y)),
			"min="+x.Min(y).String(),
			"max="+x.Max(y).String(),
			"and="+x.And(y).String(),
			"or="+x.Or(y).String(),
			"xor="+x.Xor(y).String(),
			"not="+x.Not().String(),
			fmt.Sprintf("shift=%d", n),
			"shl="+x.Lsh(n).String(),
			"shr="+x.Rsh(n).String(),
			"pow_base="+base.String(),
			fmt.Sprintf("pow_exp=%d", e),
			"pow="+flagged(pow, okPow),
			"sum_aba="+flagged(total, okTotal),
		)
	}

	// Text: what is read, and what is refused and why.
	above := new(big.Int).Add(hi, big.NewInt(1)).String()
	below := new(big.Int).Sub(lo, big.NewInt(1)).String()
	texts := []string{
		"", "+", "-", "0", "+0", "-0", "-00000", "7", "+7", "-7", "0007", "-0007",
		hi.String(), lo.String(), "+" + hi.String(), above, below, hi.String() + "0",
		"-" + new(big.Int).Abs(lo).String(), "-" + above,
		"1.0", "1 2", " 1", "1 ", "1e3", "0x10", "--1", "+-1", "-+1", "++1", "1_000", "NaN", "x", "1x",
		"١٢٣", "1\x002", "12a34", "a",
		strings.Repeat("0", 100) + "42", strings.Repeat("9", 100), strings.Repeat("9", 60) + "x",
		strings.Repeat("9", 38) + "x", strings.Repeat("9", 39) + "x", strings.Repeat("9", 57) + "x",
		strings.Repeat("1", 19) + "x" + strings.Repeat("1", 19), "-" + strings.Repeat("9", 100),
		"340282366920938463463374607431768211455", "340282366920938463463374607431768211456",
		"170141183460469231731687303715884105727", "170141183460469231731687303715884105728",
		"-170141183460469231731687303715884105728", "-170141183460469231731687303715884105729",
	}
	for range 60 {
		s := k.random(r).String()
		switch r.Intn(4) {
		case 0:
			s = "+" + strings.TrimPrefix(s, "-")
		case 1:
			s = strings.Repeat("0", r.Intn(30)) + strings.TrimPrefix(s, "-")
		case 2:
			at := r.Intn(len(s) + 1)
			s = s[:at] + string("x-+ .e_"[r.Intn(7)]) + s[at:]
		}
		texts = append(texts, s)
	}
	for _, s := range texts {
		line("parse", "in="+hex.EncodeToString([]byte(s)), outcome(k.fromStr(s)))
	}

	// Floats: the whole number a float64 holds, if it is in range.
	top := math.Ldexp(1, k.bits)
	floats := []float64{
		0, math.Copysign(0, -1), 0.99, -0.99, 1, -1, math.Nextafter(-1, 0), math.Nextafter(-1, -2), 2.5, -2.5,
		1e15 + 0.5, 0x1p70, -0x1p70, 0x1p63, 0x1p64, -0x1p63,
		top, math.Nextafter(top, 0), -top, math.Nextafter(-top, 0), top / 2, math.Nextafter(top/2, 0),
		-top / 2, math.Nextafter(-top/2, 0), math.Nextafter(-top/2, math.Inf(-1)), top * 2,
		math.NaN(), math.Inf(1), math.Inf(-1), math.SmallestNonzeroFloat64, -math.SmallestNonzeroFloat64, math.MaxFloat64,
	}
	for range 60 {
		f := math.Ldexp(r.Float64()+0.5, r.Intn(k.bits+8)-2)
		if r.Intn(2) == 0 {
			f = -f
		}
		floats = append(floats, f)
	}
	for _, f := range floats {
		field := "none"
		if x, ok := k.fromFloat(f); ok {
			field = "out=" + x.String()
		}
		line("float", fmt.Sprintf("bits=%016x", math.Float64bits(f)), field)
	}

	// JSON: a string or a bare number. null leaves the value as it was.
	documents := []string{
		`"0"`, `"42"`, `42`, `0`, `"+7"`, `"-0"`, `-0`, `"-42"`, `-42`, `"0042"`,
		`"` + hi.String() + `"`, hi.String(), `"` + lo.String() + `"`, lo.String(), `"` + above + `"`, above, `"` + below + `"`,
		`18446744073709551615`, `18446744073709551616`, `9223372036854775807`, `-9223372036854775808`, `-9223372036854775809`,
		`"x"`, `"1`, `1"`, `"1\u0030"`, `1.5`, `"1.5"`, `1e2`, `true`, ``, `""`, `" 7"`, `[1]`, `{}`, `null`,
	}
	for _, doc := range documents {
		x := k.one
		err := k.unmarshal(&x, []byte(doc))
		field := outcome(x, err)
		if doc == "null" && err == nil && x == k.one {
			field = "unchanged"
		}
		line("json", "in="+hex.EncodeToString([]byte(doc)), field)
	}

	// Messages: the value field of the protocol buffer message, at the
	// type's own length, at the length of the other size of the same kind
	// (which a reader converts from), and at lengths that are wrong.
	payloads := [][]byte{{}}
	for range 12 {
		b := make([]byte, k.bits/8)
		new(big.Int).Mod(k.random(r), modulus).FillBytes(b)
		payloads = append(payloads, b)
	}
	if k.bits == 128 {
		wideModulus := new(big.Int).Lsh(big.NewInt(1), uint(2*k.bits))
		wideLo, wideHi := big.NewInt(0), new(big.Int).Sub(wideModulus, big.NewInt(1))
		if k.signed {
			half := new(big.Int).Rsh(wideModulus, 1)
			wideLo, wideHi = new(big.Int).Neg(half), new(big.Int).Sub(half, big.NewInt(1))
		}
		wide := []*big.Int{
			big.NewInt(0), big.NewInt(1), hi, lo, new(big.Int).Add(hi, big.NewInt(1)), new(big.Int).Sub(lo, big.NewInt(1)),
			wideHi, wideLo, new(big.Int).Lsh(big.NewInt(1), uint(k.bits)), new(big.Int).Lsh(big.NewInt(1), uint(2*k.bits-2)),
		}
		if k.signed {
			wide = append(wide, big.NewInt(-1), big.NewInt(-42), new(big.Int).Neg(new(big.Int).Lsh(big.NewInt(1), uint(k.bits))))
		}
		for range 12 {
			wide = append(wide, k.random(r))
		}
		for range 12 {
			v := new(big.Int).Rand(r, wideModulus)
			if k.signed {
				v.Add(v, wideLo)
			}
			wide = append(wide, v)
		}
		for _, v := range wide {
			b := make([]byte, 2*k.bits/8)
			new(big.Int).Mod(v, wideModulus).FillBytes(b)
			payloads = append(payloads, b)
		}
	} else {
		// The narrower type's sixteen bytes, which are widened.
		narrowModulus := new(big.Int).Lsh(big.NewInt(1), uint(k.bits/2))
		narrowHi := new(big.Int).Sub(narrowModulus, big.NewInt(1))
		narrowLo := big.NewInt(0)
		if k.signed {
			half := new(big.Int).Rsh(narrowModulus, 1)
			narrowLo, narrowHi = new(big.Int).Neg(half), new(big.Int).Sub(half, big.NewInt(1))
		}
		narrow := []*big.Int{big.NewInt(0), big.NewInt(1), big.NewInt(42), narrowHi, narrowLo}
		if k.signed {
			narrow = append(narrow, big.NewInt(-1), big.NewInt(-42), new(big.Int).Add(narrowLo, big.NewInt(1)))
		}
		for range 16 {
			v := new(big.Int).Rand(r, narrowModulus)
			narrow = append(narrow, v.Add(v, narrowLo))
		}
		for _, v := range narrow {
			b := make([]byte, k.bits/16)
			new(big.Int).Mod(v, narrowModulus).FillBytes(b)
			payloads = append(payloads, b)
		}
	}
	lengths := []int{1, k.bits/8 - 1, k.bits/8 + 1, 2*k.bits/8 - 1, 2*k.bits/8 + 1, 3 * k.bits / 8, 4 * k.bits / 8}
	if k.bits != 128 {
		lengths = []int{1, k.bits/16 - 1, k.bits/16 + 1, k.bits/8 - 1, k.bits/8 + 1, 3 * k.bits / 16, 2 * k.bits / 8}
	}
	for _, n := range lengths {
		b := make([]byte, n)
		r.Read(b)
		payloads = append(payloads, b)
	}
	for _, b := range payloads {
		line("message", "value="+hex.EncodeToString(b), outcome(k.read(b)))
	}
	return w.Flush()
}
