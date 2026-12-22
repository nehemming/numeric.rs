//! Arithmetic, parsing, comparison and formatting must not allocate. A
//! counting allocator checks that across the public API.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::Write as _;

use numeric::{Error, I128, I256, N128, N192, N256, N384, N512, RoundMode, U128, U256};

thread_local! {
    /// Allocations made by this thread, so that the test harness's own
    /// threads do not disturb the count.
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call is passed straight to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Returns how many times `f` allocated.
fn allocations(f: impl FnOnce()) -> u64 {
    let before = ALLOCATIONS.with(Cell::get);
    f();
    ALLOCATIONS.with(Cell::get) - before
}

/// Text written to a fixed buffer, for formatting with nowhere to allocate.
struct Fixed {
    buf: [u8; 320],
    len: usize,
}

impl std::fmt::Write for Fixed {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.len + s.len();
        self.buf
            .get_mut(self.len..end)
            .ok_or(std::fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[test]
fn the_counter_sees_an_allocation() {
    assert!(allocations(|| drop(black_box(vec![1u8; 64]))) > 0);
}

macro_rules! no_allocations {
    ($name:ident, $ty:ty) => {
        #[test]
        fn $name() {
            type T = $ty;
            let x = black_box(T::MAX >> 3);
            let y = black_box(T::from(1_000_003u32));
            let text = black_box("123456789012345678901234567890");
            let vals = black_box([y, y, y]);
            let mut vec = Vec::with_capacity(512);
            let mut fixed = Fixed {
                buf: [0; 320],
                len: 0,
            };

            let count = allocations(|| {
                for _ in 0..200 {
                    let mut sink = x.checked_add(y).unwrap();
                    sink = sink.checked_sub(y).unwrap();
                    sink = sink.overflowing_mul(y).0;
                    sink = sink
                        .wrapping_mul(x)
                        .wrapping_add(y)
                        .wrapping_sub(x)
                        .wrapping_neg();
                    let (q, m) = x.checked_div_rem(sink | y).unwrap();
                    sink = q.checked_add(m).unwrap();
                    sink = sink.overflowing_pow(3).0;
                    sink = ((sink & x) ^ y) << 7 >> 9;
                    sink = !sink;
                    let p = T::from_ascii(text.as_bytes()).unwrap();
                    let parsed: T = text.parse().unwrap();
                    let s = T::checked_sum(vals).unwrap();
                    let (total, _) = T::overflowing_sum(vals);
                    sink = sink.max(p).min(s).max(parsed.min(total));
                    sink = [sink, y].into_iter().fold(T::ZERO, T::wrapping_add);

                    // Failures cost nothing either.
                    assert_eq!("12x".parse::<T>(), Err(Error::InvalidCharacter));
                    assert_eq!(T::MAX.checked_add(T::ONE), None);
                    assert_eq!(T::try_from(&[0u8; 3][..]), Err(Error::InvalidBinary));

                    vec.clear();
                    write!(vec, "{x} {x:x} {x:>60} {x:+}").unwrap();
                    fixed.len = 0;
                    write!(fixed, "{x} {x:#X} {x:?} {}", Error::IntegerOutOfRange).unwrap();
                    let bytes = x.to_be_bytes();
                    sink = sink.wrapping_add(T::from_be_bytes(bytes));
                    sink = sink.wrapping_add(T::try_from(&bytes[..]).unwrap());
                    let order = sink.cmp(&x) as i32 + sink.signum();
                    let bits = sink.bit_len() + sink.trailing_zeros() + sink.bit(5) as u32;
                    let f = sink.to_f64();
                    let back = T::from_f64(f / 2.0);
                    let narrow = (i64::try_from(sink).ok(), u64::try_from(sink).ok());
                    black_box((sink, order, bits, back, narrow));
                }
            });
            assert_eq!(count, 0, "allocations in the core API");
            assert!(fixed.len > 0 && !vec.is_empty());
        }
    };
}

no_allocations!(i128_does_not_allocate, I128);
no_allocations!(u128_does_not_allocate, U128);
no_allocations!(i256_does_not_allocate, I256);
no_allocations!(u256_does_not_allocate, U256);

macro_rules! decimal_no_allocations {
    ($name:ident, $ty:ty) => {
        #[test]
        fn $name() {
            type T = $ty;
            #[derive(Clone, Copy)]
            struct Level {
                price: T,
                qty: T,
            }

            let parse = |s: &str| s.parse::<T>().unwrap();
            let x = black_box(parse("123456789.123456789"));
            let y = black_box(parse("-0.000977"));
            let third = black_box(T::ONE / T::from(3));
            let text = black_box("~-12345678901234567.123456789012345678e-3");
            let vals = black_box([x, y, third, T::MAX, T::MAX, -T::MAX]);
            let levels: Vec<Level> = (0..64)
                .map(|i| Level {
                    price: parse("100") + T::from(i * 7 % 23) / T::from(8),
                    qty: T::from(i),
                })
                .collect();
            let mut bands: Vec<Level> = Vec::with_capacity(levels.len());
            let mut scratch = levels.clone();
            let mut vec = Vec::with_capacity(1024);
            let mut fixed = Fixed {
                buf: [0; 320],
                len: 0,
            };

            let count = allocations(|| {
                for _ in 0..100 {
                    let mut sink = x + y - third;
                    sink *= y;
                    sink /= third;
                    sink = sink % x + (-sink).abs();
                    let (q, r) = x.div_rem(y);
                    sink += q * r;
                    // Every path of a power: short, long and reciprocal.
                    sink += third.pow(2) + y.pow(7) + x.pow(-3) + parse("1.0001").pow(900);
                    for mode in RoundMode::ALL {
                        sink += x.round(3, mode) + third.round(-1, mode) + x.quantize(y, mode);
                        sink += x.round_significant(4, mode);
                    }
                    sink = sink.trunc(4).floor().ceil().as_exact();
                    let p = T::from_ascii(text.as_bytes()).unwrap();
                    let strict = T::from_str_exact("17.25").unwrap();
                    sink = sink.max(p).min(strict) + T::sum(&vals) + T::avg(&vals);
                    sink += vals.iter().sum::<T>() + vals.iter().product::<T>();

                    // Failures cost nothing either.
                    assert_eq!("12x".parse::<T>(), Err(Error::InvalidCharacter));
                    assert_eq!(T::from_str_exact("~1"), Err(Error::NotExact));
                    assert_eq!(T::try_from(&[0u8; 3][..]), Err(Error::InvalidBinary));
                    assert!((x / T::ZERO).is_nan() && (T::MAX + T::MAX).has_overflow());

                    vec.clear();
                    write!(vec, "{x} {third} {x:>60} {x:+.4} {third:.50} {:e}", T::MAX).unwrap();
                    fixed.len = 0;
                    write!(fixed, "{x} {x:?} {:.2} {}", T::NAN, RoundMode::HalfEven).unwrap();
                    let bytes = sink.to_be_bytes();
                    sink += T::from_be_bytes(bytes).unwrap() + T::try_from(&bytes[..]).unwrap();
                    let order = sink.cmp(&x) as i32 + sink.signum() + (sink == x) as i32;
                    let digits = sink.precision() + sink.scale();
                    let f = sink.to_f64();
                    let back = T::from_f64(f / 3.0) + T::from_f64(0.1) + T::from(i128::MIN);
                    let narrow = (
                        i64::try_from(sink).ok(),
                        u128::try_from(sink).ok(),
                        sink.to_i64_saturating(),
                    );
                    let wide = (
                        I128::try_from(x).ok(),
                        U128::try_from(x).ok(),
                        T::from(I128::MAX),
                    );

                    bands.clear();
                    T::band(
                        &mut bands,
                        levels.iter().copied(),
                        strict,
                        RoundMode::Floor,
                        |l| &mut l.price,
                        |band, l| band.qty += l.qty,
                    );
                    scratch.clear();
                    scratch.extend_from_slice(&levels);
                    T::band_in_place_by(
                        &mut scratch,
                        |price| price.round(0, RoundMode::HalfEven),
                        |l| &mut l.price,
                        |band, l| band.qty += l.qty,
                    );
                    black_box((
                        sink,
                        order,
                        digits,
                        back,
                        narrow,
                        wide,
                        bands.len(),
                        scratch.len(),
                    ));
                }
            });
            assert_eq!(count, 0, "allocations in the core API");
            assert!(fixed.len > 0 && !vec.is_empty() && !bands.is_empty());
        }
    };
}

decimal_no_allocations!(n128_does_not_allocate, N128);
decimal_no_allocations!(n192_does_not_allocate, N192);
decimal_no_allocations!(n256_does_not_allocate, N256);
decimal_no_allocations!(n384_does_not_allocate, N384);
decimal_no_allocations!(n512_does_not_allocate, N512);
