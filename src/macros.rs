//! Trait implementations that are the same for every integer type.

/// Implements the arithmetic, bitwise and shift operators, their assigning
/// forms, and `Sum` and `Product`, for an integer type that has the
/// `checked_*` methods, the bitwise fields of a tuple struct, and
/// `unbounded_shl` and `unbounded_shr`.
macro_rules! impl_int_ops {
    ($ty:ident) => {
        impl core::ops::Add for $ty {
            type Output = $ty;
            /// Panics if the sum is out of range, in every build profile.
            #[inline]
            #[track_caller]
            fn add(self, rhs: $ty) -> $ty {
                match self.checked_add(rhs) {
                    Some(v) => v,
                    None => panic!("attempt to add with overflow"),
                }
            }
        }

        impl core::ops::Sub for $ty {
            type Output = $ty;
            /// Panics if the difference is out of range, in every build
            /// profile.
            #[inline]
            #[track_caller]
            fn sub(self, rhs: $ty) -> $ty {
                match self.checked_sub(rhs) {
                    Some(v) => v,
                    None => panic!("attempt to subtract with overflow"),
                }
            }
        }

        impl core::ops::Mul for $ty {
            type Output = $ty;
            /// Panics if the product is out of range, in every build
            /// profile.
            #[inline]
            #[track_caller]
            fn mul(self, rhs: $ty) -> $ty {
                match self.checked_mul(rhs) {
                    Some(v) => v,
                    None => panic!("attempt to multiply with overflow"),
                }
            }
        }

        impl core::ops::Div for $ty {
            type Output = $ty;
            /// Panics if `rhs` is zero or the quotient is out of range.
            #[inline]
            #[track_caller]
            fn div(self, rhs: $ty) -> $ty {
                if rhs.is_zero() {
                    panic!("attempt to divide by zero");
                }
                match self.checked_div(rhs) {
                    Some(v) => v,
                    None => panic!("attempt to divide with overflow"),
                }
            }
        }

        impl core::ops::Rem for $ty {
            type Output = $ty;
            /// Panics if `rhs` is zero.
            #[inline]
            #[track_caller]
            fn rem(self, rhs: $ty) -> $ty {
                match self.checked_rem(rhs) {
                    Some(v) => v,
                    None => panic!("attempt to calculate the remainder with a divisor of zero"),
                }
            }
        }

        impl core::ops::BitAnd for $ty {
            type Output = $ty;
            #[inline]
            fn bitand(self, rhs: $ty) -> $ty {
                $ty(self.0 & rhs.0)
            }
        }

        impl core::ops::BitOr for $ty {
            type Output = $ty;
            #[inline]
            fn bitor(self, rhs: $ty) -> $ty {
                $ty(self.0 | rhs.0)
            }
        }

        impl core::ops::BitXor for $ty {
            type Output = $ty;
            #[inline]
            fn bitxor(self, rhs: $ty) -> $ty {
                $ty(self.0 ^ rhs.0)
            }
        }

        impl core::ops::Not for $ty {
            type Output = $ty;
            #[inline]
            fn not(self) -> $ty {
                $ty(!self.0)
            }
        }

        impl core::ops::Shl<u32> for $ty {
            type Output = $ty;
            /// The same as `unbounded_shl`: never panics, and a shift of
            /// the type's width or more gives zero.
            #[inline]
            fn shl(self, n: u32) -> $ty {
                self.unbounded_shl(n)
            }
        }

        impl core::ops::Shr<u32> for $ty {
            type Output = $ty;
            /// The same as `unbounded_shr`: never panics, and a shift of
            /// the type's width or more leaves only the sign.
            #[inline]
            fn shr(self, n: u32) -> $ty {
                self.unbounded_shr(n)
            }
        }

        impl_int_ops!(@assign $ty, AddAssign, add_assign, +);
        impl_int_ops!(@assign $ty, SubAssign, sub_assign, -);
        impl_int_ops!(@assign $ty, MulAssign, mul_assign, *);
        impl_int_ops!(@assign $ty, DivAssign, div_assign, /);
        impl_int_ops!(@assign $ty, RemAssign, rem_assign, %);
        impl_int_ops!(@assign $ty, BitAndAssign, bitand_assign, &);
        impl_int_ops!(@assign $ty, BitOrAssign, bitor_assign, |);
        impl_int_ops!(@assign $ty, BitXorAssign, bitxor_assign, ^);

        impl core::ops::ShlAssign<u32> for $ty {
            #[inline]
            fn shl_assign(&mut self, n: u32) {
                *self = *self << n;
            }
        }

        impl core::ops::ShrAssign<u32> for $ty {
            #[inline]
            fn shr_assign(&mut self, n: u32) {
                *self = *self >> n;
            }
        }

        impl core::iter::Sum for $ty {
            /// Panics if the running total goes out of range. Use
            /// `checked_sum` or `overflowing_sum` to find out instead.
            #[track_caller]
            fn sum<I: Iterator<Item = $ty>>(iter: I) -> $ty {
                iter.fold($ty::ZERO, |total, v| total + v)
            }
        }

        impl<'a> core::iter::Sum<&'a $ty> for $ty {
            #[track_caller]
            fn sum<I: Iterator<Item = &'a $ty>>(iter: I) -> $ty {
                iter.fold($ty::ZERO, |total, v| total + *v)
            }
        }

        impl core::iter::Product for $ty {
            /// Panics if the running product goes out of range.
            #[track_caller]
            fn product<I: Iterator<Item = $ty>>(iter: I) -> $ty {
                iter.fold($ty::ONE, |total, v| total * v)
            }
        }

        impl<'a> core::iter::Product<&'a $ty> for $ty {
            #[track_caller]
            fn product<I: Iterator<Item = &'a $ty>>(iter: I) -> $ty {
                iter.fold($ty::ONE, |total, v| total * *v)
            }
        }
    };
    (@assign $ty:ident, $trait:ident, $method:ident, $op:tt) => {
        impl core::ops::$trait for $ty {
            #[inline]
            #[track_caller]
            fn $method(&mut self, rhs: $ty) {
                *self = *self $op rhs;
            }
        }
    };
}

/// Implements `From<$from> for $ty` through the inner native integer, for
/// source types that always fit.
macro_rules! impl_int_from {
    ($ty:ident, $inner:ty, $($from:ty),+) => {
        $(
            impl From<$from> for $ty {
                #[inline]
                fn from(v: $from) -> $ty {
                    $ty(v as $inner)
                }
            }
        )+
    };
}

/// Implements `TryFrom<$from> for $ty` through the inner native integer, for
/// source types that may not fit.
macro_rules! impl_int_try_from {
    ($ty:ident, $inner:ty, $($from:ty),+) => {
        $(
            impl TryFrom<$from> for $ty {
                type Error = $crate::Error;
                #[inline]
                fn try_from(v: $from) -> Result<$ty, $crate::Error> {
                    match <$inner>::try_from(v) {
                        Ok(v) => Ok($ty(v)),
                        Err(_) => Err($crate::Error::IntegerOutOfRange),
                    }
                }
            }
        )+
    };
}

/// Implements `TryFrom<$ty> for $to` through the inner native integer.
macro_rules! impl_int_try_into {
    ($ty:ident, $($to:ty),+) => {
        $(
            impl TryFrom<$ty> for $to {
                type Error = $crate::Error;
                #[inline]
                fn try_from(v: $ty) -> Result<$to, $crate::Error> {
                    match <$to>::try_from(v.0) {
                        Ok(v) => Ok(v),
                        Err(_) => Err($crate::Error::IntegerOutOfRange),
                    }
                }
            }
        )+
    };
}

pub(crate) use {impl_int_from, impl_int_ops, impl_int_try_from, impl_int_try_into};
