package main

import (
	"bufio"
	"encoding/hex"
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"strings"

	"github.com/nehemming/numeric/encoding/nproto"
	gdecimal "google.golang.org/genproto/googleapis/type/decimal"
	"google.golang.org/protobuf/proto"
)

// gkind is one type's way to and from a google.type.Decimal.
type gkind struct {
	name string
	// write returns the message for the value the text stands for.
	write func(text string) (*gdecimal.Decimal, error)
	// read returns what is read from a message: "out=" and the value, or
	// "err=" and the kind of error.
	read func(d *gdecimal.Decimal) string
	// texts returns n texts of random values of the type.
	texts func(r *rand.Rand, n int) []string
	// edges are texts at the ends of the type's range and past them.
	edges []string
}

func gDecimal[T decimal[T]](
	k dkind[T],
	build func(T) (*gdecimal.Decimal, error),
	take func(*gdecimal.Decimal) (T, error),
) gkind {
	nines := strings.Repeat("9", k.whole)
	max := nines + "." + strings.Repeat("9", k.places)
	tiny := "0." + strings.Repeat("0", k.places-1) + "1"
	return gkind{
		name: k.name,
		write: func(text string) (*gdecimal.Decimal, error) {
			v, err := k.fromStr(text)
			must(err)
			return build(v)
		},
		read: func(d *gdecimal.Decimal) string { return result(take(d)) },
		texts: func(r *rand.Rand, n int) []string {
			out := make([]string, n)
			for i := range out {
				out[i] = k.random(r).String()
			}
			return out
		},
		edges: []string{
			max, "-" + max, tiny, "-" + tiny, nines, "-" + nines,
			"1" + strings.Repeat("0", k.whole), "-1" + strings.Repeat("0", k.whole),
			"0." + strings.Repeat("0", k.places) + "1", "1." + strings.Repeat("0", k.places+3),
			"1e" + fmt.Sprint(k.whole-1), "1e" + fmt.Sprint(k.whole), "1e-" + fmt.Sprint(k.places), "1e-" + fmt.Sprint(k.places+1),
			nines + "e0", "0." + nines + "E+" + fmt.Sprint(k.whole),
		},
	}
}

func gInteger[T integer[T]](
	k kind[T],
	build func(T) *gdecimal.Decimal,
	take func(*gdecimal.Decimal) (T, error),
) gkind {
	lo, hi, _ := k.limits()
	return gkind{
		name: k.name,
		write: func(text string) (*gdecimal.Decimal, error) {
			v, err := k.fromStr(text)
			must(err)
			return build(v), nil
		},
		read: func(d *gdecimal.Decimal) string {
			v, err := take(d)
			if err != nil {
				return "err=" + errKind(err)
			}
			return "out=" + fmt.Sprint(v)
		},
		texts: func(r *rand.Rand, n int) []string {
			out := make([]string, n)
			for i := range out {
				out[i] = k.random(r).String()
			}
			return out
		},
		edges: []string{
			hi.String(), lo.String(), "+" + hi.String(),
			hi.String() + "0", lo.String() + "0",
			strings.Replace(hi.String(), hi.String()[:1], "9", 1) + "9",
			"0" + hi.String(), "000000000000000000000000000000000000000000000000000000000000000000000000000000000000001",
		},
	}
}

// writeGoogle writes what nproto makes of google.type.Decimal for every
// type: the message for a value, and the value read from a message.
func writeGoogle(dir, commit string) error {
	f, err := os.Create(filepath.Join(dir, "google_decimal.tsv"))
	if err != nil {
		return err
	}
	defer f.Close()
	w := bufio.NewWriter(f)
	defer w.Flush()

	fmt.Fprintf(w, "# Golden vectors for google.type.Decimal, written by tests/golden/gen. Do not edit.\n")
	fmt.Fprintf(w, "# Source: github.com/nehemming/numeric at %s\n", commit)
	fmt.Fprintf(w, "# Text is in hexadecimal, as it may hold any bytes.\n")

	kinds := []gkind{
		gDecimal(n128Kind(), nproto.NewDecimalN128, nproto.FromDecimalN128),
		gDecimal(n192Kind(), nproto.NewDecimalN192, nproto.FromDecimalN192),
		gDecimal(n256Kind(), nproto.NewDecimalN256, nproto.FromDecimalN256),
		gDecimal(n384Kind(), nproto.NewDecimalN384, nproto.FromDecimalN384),
		gDecimal(n512Kind(), nproto.NewDecimalN512, nproto.FromDecimalN512),
		gInteger(i128Kind(), nproto.NewDecimalI128, nproto.FromDecimalI128),
		gInteger(u128Kind(), nproto.NewDecimalU128, nproto.FromDecimalU128),
		gInteger(i256Kind(), nproto.NewDecimalI256, nproto.FromDecimalI256),
		gInteger(u256Kind(), nproto.NewDecimalU256, nproto.FromDecimalU256),
	}

	// Text a Decimal may hold, well formed and not.
	common := []string{
		"", "0", "1", "-1", "+1", "-0", "+0", "00", "007", "42", "-42",
		"1.5", "-1.5", "+1.5", ".5", "-.5", "5.", "0.5", "1.0", "1.50", "0.0", "-0.0",
		"1e3", "1E3", "1e+3", "1E+3", "1e-3", "2.5E-1", "2.5e8", "2.5E+8", "2.5E0", "25e-1", "-25E-1",
		"1e0", "1e00", "1e", "1e+", "1e-", "e5", "E", "1ee3", "1e3e3", "1e+-3", "1e3.5",
		"1e99", "1e-99", "1e999999999999999999999", "0e999999999999999999999", "0e-999999999999999999999",
		" 1", "1 ", " 1 ", "\t1\n", "\r\n1.5\r\n", "1 000", "1,000", "1_000", "1'000", "1,5",
		"+", "-", ".", "+.", "-.", "..", "1..5", "1.2.3", "--1", "++1", "+-1", "-+1", "1-", "1+", "1-1",
		"NaN", "nan", "Inf", "-Inf", "infinity", "~1", "~~1", "<1", "~<1", "-<1", "~", "<",
		"abc", "1a", "a1", "0x10", "0b1", "1f", "1d", "$1", "1%", "\x00", "1\x00", "\xff", "\u0661\u0662", "\u00bd", "１",
		"null", "true", "\"1\"", "{}",
	}

	line := func(kind string, fields ...string) {
		fmt.Fprintln(w, kind+"\t"+strings.Join(fields, "\t"))
	}
	for i, k := range kinds {
		r := rand.New(rand.NewSource(int64(9000 + i)))

		// Values to messages, and back.
		for _, text := range append(k.texts(r, 120), "0", "1", "-1", "42") {
			if strings.HasPrefix(text, "-") && strings.HasPrefix(k.name, "u") {
				continue
			}
			d, err := k.write(text)
			if err != nil {
				line("write", "type="+k.name, "in="+text, "err="+decErrKind(err))
				continue
			}
			wire, err := proto.MarshalOptions{Deterministic: true}.Marshal(d)
			must(err)
			line("write", "type="+k.name, "in="+text, "wire="+hex.EncodeToString(wire), k.read(d))
		}

		// Messages to values.
		texts := append([]string{}, common...)
		texts = append(texts, k.edges...)
		for _, t := range k.texts(r, 60) {
			// The text of a value, exact or not, and that text with an
			// exponent that moves the point.
			texts = append(texts, t, t+"e"+fmt.Sprint(r.Intn(7)-3))
		}
		for _, text := range texts {
			line("read", "type="+k.name, "text="+hex.EncodeToString([]byte(text)), k.read(&gdecimal.Decimal{Value: text}))
		}
	}
	// A message that is not there reads as zero.
	line("absent", "type=n256", result(nproto.FromDecimalN256(nil)))
	return w.Flush()
}
