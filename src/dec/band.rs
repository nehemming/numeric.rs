//! Banding: gathering items into price bands and merging those that share
//! one. The decimal types each expose it for their own value; the work is
//! here, once.

use crate::RoundMode;
use core::cmp::Ordering;

/// What banding needs of a decimal type.
pub(crate) trait Price: Copy + Ord {
    fn is_exact(self) -> bool;
    fn has_underflow(self) -> bool;
    fn larger(self, other: Self) -> Self;
    fn quantize(self, step: Self, mode: RoundMode) -> Self;
    fn add(self, other: Self) -> Self;
    fn sub(self, other: Self) -> Self;
    fn abs(self) -> Self;
}

/// Where the bands are kept, and the item now being placed.
pub(crate) trait Store<D> {
    /// The number of bands so far.
    fn len(&self) -> usize;
    /// The price of the band at `at`.
    fn band(&mut self, at: usize) -> &mut D;
    /// Merges the item into the band at `at`.
    fn merge(&mut self, at: usize);
    /// Makes the item a new band at `at`, moving the later bands up, and
    /// gives it the price `band`.
    fn insert(&mut self, at: usize, band: D);
}

/// The state carried from one item to the next.
///
/// The bands found so far are kept in band order, ascending or descending
/// as `dir` says.
///
/// Rounding a price to a step costs a division, and in a sorted feed most
/// items fall in the band of the item before. For a fixed step that can
/// often be seen without dividing. Rounding is monotonic: a price between
/// two prices of one band is in that band too. So a span of prices known to
/// share the previous item's band is kept, and a price inside it joins that
/// band directly. The span starts as the band and the price that produced
/// it, since a band rounds to itself, and for the two modes whose bands are
/// plain intervals it is the whole band at once: `[band, band+step)`
/// rounding down, `(band-step, band]` rounding up. Only exact values take
/// part, because an inexact price stands for a value a little beyond its
/// digits, which may round differently from the exact price with the same
/// digits.
pub(crate) struct Bander<D> {
    /// The order of the bands, once two have been met.
    dir: Option<Ordering>,
    /// The span of exact prices known to be in the band `last`, which is the
    /// band of the previous item.
    lo: D,
    hi: D,
    lo_open: bool,
    hi_open: bool,
    last: Option<usize>,
    /// The fixed step and mode, or `None` when a function chooses the band.
    fixed: Option<(D, RoundMode)>,
    width: D,
}

impl<D: Price> Bander<D> {
    /// Bands of the width `step`, each price rounded to one by `mode`.
    pub(crate) fn fixed(step: D, mode: RoundMode) -> Self {
        Bander {
            dir: None,
            lo: step,
            hi: step,
            lo_open: false,
            hi_open: false,
            last: None,
            fixed: Some((step, mode)),
            width: step.abs(),
        }
    }

    /// Bands chosen by a function, which [`place`](Self::place) is given.
    pub(crate) fn by(zero: D) -> Self {
        Bander {
            dir: None,
            lo: zero,
            hi: zero,
            lo_open: false,
            hi_open: false,
            last: None,
            fixed: None,
            width: zero,
        }
    }

    /// Places the store's current item, whose price is `p`. `choose` gives
    /// the band of a price when no fixed step does.
    pub(crate) fn place(
        &mut self,
        p: D,
        store: &mut impl Store<D>,
        choose: &mut impl FnMut(D) -> D,
    ) {
        let exact = self.fixed.is_some() && p.is_exact();
        if let (true, Some(last)) = (exact, self.last) {
            let (below, above) = (p.cmp(&self.lo), p.cmp(&self.hi));
            if (below == Ordering::Greater || below == Ordering::Equal && !self.lo_open)
                && (above == Ordering::Less || above == Ordering::Equal && !self.hi_open)
            {
                store.merge(last);
                return;
            }
        }

        let b = match self.fixed {
            Some((step, mode)) => p.quantize(step, mode),
            None => choose(p),
        };

        // Find the band: `at` is where it is, or where it is to be inserted.
        let end = store.len();
        let (mut at, mut found, mut in_order) = (end, false, true);
        if end > 0 {
            // The last band first: items in order either extend it or follow
            // it.
            let c = b.cmp(store.band(end - 1));
            if c == Ordering::Equal {
                (at, found) = (end - 1, true);
            } else if c != *self.dir.get_or_insert(c) {
                let dir = c.reverse();
                // Out of order: find the first band at or beyond `b`. The
                // last band is known to lie beyond it.
                let (mut from, mut to) = (0, end - 1);
                while from < to {
                    let mid = (from + to) / 2;
                    if (*store.band(mid)).cmp(&b) == dir.reverse() {
                        from = mid + 1;
                    } else {
                        to = mid;
                    }
                }
                at = from;
                found = (*store.band(from)).cmp(&b) == Ordering::Equal;
                in_order = false;
            }
        }
        if found {
            if !b.is_exact() {
                // The band is as doubtful as its most doubtful member: a
                // marked price takes the place of an unmarked one. Of two
                // that are both marked, or both not, the larger is the one
                // that claims less, and puts zeros of either sign in a fixed
                // order, so that the order the items came in does not show.
                let have = store.band(at);
                if b.has_underflow() && !have.has_underflow() {
                    *have = b;
                } else if b.has_underflow() == have.has_underflow() {
                    *have = have.larger(b);
                }
            }
            store.merge(at);
        } else {
            store.insert(at, b);
        }

        // What is now known about the band at `at`. Nothing is kept for an
        // item that arrived out of order: the next is then unlikely to share
        // its band, and working out the span would be wasted.
        let same = found && self.last == Some(at);
        self.last = None;
        let Some((_, mode)) = self.fixed else {
            return;
        };
        if !exact || !in_order || !b.is_exact() {
            return; // an exact band also means the step is exact and not zero
        }
        match mode {
            RoundMode::Floor => {
                let edge = b.add(self.width);
                if edge.is_exact() {
                    (self.lo, self.hi, self.lo_open, self.hi_open) = (b, edge, false, true);
                    self.last = Some(at);
                    return;
                }
            }
            RoundMode::Ceiling => {
                let edge = b.sub(self.width);
                if edge.is_exact() {
                    (self.lo, self.hi, self.lo_open, self.hi_open) = (edge, b, true, false);
                    self.last = Some(at);
                    return;
                }
            }
            // The other modes have no simple interval: handled below.
            _ => {}
        }
        // Any other mode, or a band at the edge of the range: the prices
        // seen in the band so far, and the band itself.
        if !same {
            // A span carried over from the same band is a closed one: the
            // band's far edge was out of range last time too.
            (self.lo, self.hi, self.lo_open, self.hi_open) = (b, b, false, false);
        }
        if p < self.lo {
            self.lo = p;
        }
        if p > self.hi {
            self.hi = p;
        }
        self.last = Some(at);
    }
}

/// Bands appended to a vector, from items that arrive one at a time.
struct Appended<'a, T, P, M> {
    dst: &'a mut Vec<T>,
    base: usize,
    item: Option<T>,
    price: P,
    merge: M,
}

impl<T, D: Copy, P: FnMut(&mut T) -> &mut D, M: FnMut(&mut T, &T)> Store<D>
    for Appended<'_, T, P, M>
{
    fn len(&self) -> usize {
        self.dst.len() - self.base
    }

    fn band(&mut self, at: usize) -> &mut D {
        (self.price)(&mut self.dst[self.base + at])
    }

    fn merge(&mut self, at: usize) {
        if let Some(item) = &self.item {
            (self.merge)(&mut self.dst[self.base + at], item);
        }
    }

    fn insert(&mut self, at: usize, band: D) {
        if let Some(item) = self.item.take() {
            self.dst.push(item);
            let at = self.base + at;
            self.dst[at..].rotate_right(1);
            *(self.price)(&mut self.dst[at]) = band;
        }
    }
}

/// Appends the bands of `items` to `dst`.
pub(crate) fn append<T, D: Price>(
    dst: &mut Vec<T>,
    items: impl IntoIterator<Item = T>,
    mut bander: Bander<D>,
    mut choose: impl FnMut(D) -> D,
    price: impl FnMut(&mut T) -> &mut D,
    merge: impl FnMut(&mut T, &T),
) {
    let base = dst.len();
    let mut store = Appended {
        dst,
        base,
        item: None,
        price,
        merge,
    };
    for mut item in items {
        let p = *(store.price)(&mut item);
        store.item = Some(item);
        bander.place(p, &mut store, &mut choose);
    }
}

/// Bands kept at the front of the vector their items are in.
struct InPlace<'a, T, P, M> {
    items: &'a mut Vec<T>,
    /// The number of bands, which are the items before this.
    bands: usize,
    /// The item being placed, at or after `bands`.
    item: usize,
    price: P,
    merge: M,
}

impl<T, D: Copy, P: FnMut(&mut T) -> &mut D, M: FnMut(&mut T, &T)> Store<D>
    for InPlace<'_, T, P, M>
{
    fn len(&self) -> usize {
        self.bands
    }

    fn band(&mut self, at: usize) -> &mut D {
        (self.price)(&mut self.items[at])
    }

    fn merge(&mut self, at: usize) {
        let (bands, rest) = self.items.split_at_mut(self.item);
        (self.merge)(&mut bands[at], &rest[0]);
    }

    fn insert(&mut self, at: usize, band: D) {
        self.items.swap(self.bands, self.item);
        self.items[at..=self.bands].rotate_right(1);
        self.bands += 1;
        *(self.price)(&mut self.items[at]) = band;
    }
}

/// Replaces `items` with its bands.
pub(crate) fn in_place<T, D: Price>(
    items: &mut Vec<T>,
    mut bander: Bander<D>,
    mut choose: impl FnMut(D) -> D,
    price: impl FnMut(&mut T) -> &mut D,
    merge: impl FnMut(&mut T, &T),
) {
    let count = items.len();
    let mut store = InPlace {
        items,
        bands: 0,
        item: 0,
        price,
        merge,
    };
    for i in 0..count {
        store.item = i;
        let p = *(store.price)(&mut store.items[i]);
        bander.place(p, &mut store, &mut choose);
    }
    let bands = store.bands;
    items.truncate(bands);
}
