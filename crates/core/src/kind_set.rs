//! A set of technologies or buildings kept as one bit per kind: `BTreeSet`'s order, serialized
//! form and the part of its interface the engine uses, without its allocations.

use crate::types::{BuildingKind, TechId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::marker::PhantomData;

/// A fieldless enum of at most 64 kinds.
pub trait Kind: Copy + 'static {
    /// Every kind in declaration order, so `KINDS[k.index()]` is `k`.
    const KINDS: &'static [Self];
    fn index(self) -> usize;
}

macro_rules! kind {
    ($kind:ty, $all:expr, $retired:expr) => {
        impl Kind for $kind {
            const KINDS: &'static [Self] = &{
                // `ALL` can skip retired kinds. Leaving a kind out of both lists fails to compile
                // here, or for the last kinds of the enum trips the assertion in `insert`.
                let (all, retired) = ($all, $retired);
                let mut kinds = [all[0]; $all.len() + $retired.len()];
                assert!(kinds.len() <= 64);
                let mut i = 0;
                while i < kinds.len() {
                    let kind = if i < all.len() {
                        all[i]
                    } else {
                        retired[i - all.len()]
                    };
                    kinds[kind as usize] = kind;
                    i += 1;
                }
                let mut i = 0;
                while i < kinds.len() {
                    assert!(kinds[i] as usize == i);
                    i += 1;
                }
                kinds
            };
            fn index(self) -> usize {
                self as usize
            }
        }
        const _: &[$kind] = <$kind as Kind>::KINDS;
    };
}
kind!(TechId, TechId::ALL, [TechId::Irrigation; 0]);
// Retired buildings, which old saves can still hold.
kind!(
    BuildingKind,
    BuildingKind::ALL,
    [BuildingKind::Castle, BuildingKind::StarFort]
);

pub struct KindSet<T> {
    bits: u64,
    kind: PhantomData<T>,
}

impl<T: Kind> KindSet<T> {
    pub const fn new() -> Self {
        Self {
            bits: 0,
            kind: PhantomData,
        }
    }

    pub fn len(&self) -> usize {
        self.bits.count_ones() as usize
    }

    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }

    pub fn clear(&mut self) {
        self.bits = 0;
    }

    #[inline]
    pub fn contains(&self, kind: &T) -> bool {
        self.bits & (1 << kind.index()) != 0
    }

    #[inline(always)]
    pub const fn bits(&self) -> u64 {
        self.bits
    }
}

impl KindSet<BuildingKind> {
    /// O(1) bitmask check equivalent to `crate::data::has_building(self, required)`,
    /// matching `required` or any higher tier in its upgrade chain.
    #[inline]
    pub fn has_building(&self, required: BuildingKind) -> bool {
        static SATISFIERS: std::sync::OnceLock<[u64; 64]> = std::sync::OnceLock::new();
        let table = SATISFIERS.get_or_init(|| {
            let mut table = [0u64; 64];
            for &req in BuildingKind::KINDS {
                let mut mask = 0u64;
                for &built in BuildingKind::KINDS {
                    if crate::data::building_satisfies(built, req) {
                        mask |= 1u64 << built.index();
                    }
                }
                table[req.index()] = mask;
            }
            table
        });
        (self.bits & table[required.index()]) != 0
    }
}

impl<T: Kind> KindSet<T> {
    /// Length of the contiguous prefix `0..k` present in the set.
    #[inline]
    pub fn trailing_ones(&self) -> usize {
        self.bits.trailing_ones() as usize
    }

    /// Adds `kind`; true if it was not in the set.
    pub fn insert(&mut self, kind: T) -> bool {
        debug_assert!(kind.index() < T::KINDS.len(), "kind missing from KINDS");
        let added = !self.contains(&kind);
        self.bits |= 1 << kind.index();
        added
    }

    /// Takes `kind` out; true if it was in the set.
    pub fn remove(&mut self, kind: &T) -> bool {
        let held = self.contains(kind);
        self.bits &= !(1 << kind.index());
        held
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        for kind in self.iter() {
            if !keep(kind) {
                self.remove(kind);
            }
        }
    }

    pub fn iter(&self) -> Iter<T> {
        Iter {
            bits: self.bits,
            kind: PhantomData,
        }
    }
}

/// The kinds of a set in declaration order.
pub struct Iter<T> {
    bits: u64,
    kind: PhantomData<T>,
}

impl<T: Kind> Iterator for Iter<T> {
    type Item = &'static T;
    fn next(&mut self) -> Option<&'static T> {
        let kind = T::KINDS.get(self.bits.trailing_zeros() as usize)?;
        self.bits &= self.bits - 1;
        Some(kind)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.bits.count_ones() as usize;
        (left, Some(left))
    }
}

impl<T: Kind> DoubleEndedIterator for Iter<T> {
    fn next_back(&mut self) -> Option<&'static T> {
        let last = self.bits.checked_ilog2()?;
        self.bits &= !(1 << last);
        T::KINDS.get(last as usize)
    }
}

impl<T: Kind> ExactSizeIterator for Iter<T> {}

impl<T: Kind> IntoIterator for &KindSet<T> {
    type Item = &'static T;
    type IntoIter = Iter<T>;
    fn into_iter(self) -> Iter<T> {
        self.iter()
    }
}

impl<T: Kind> IntoIterator for KindSet<T> {
    type Item = T;
    type IntoIter = std::iter::Copied<Iter<T>>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter().copied()
    }
}

impl<T: Kind> Extend<T> for KindSet<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, kinds: I) {
        for kind in kinds {
            self.insert(kind);
        }
    }
}

impl<T: Kind> FromIterator<T> for KindSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(kinds: I) -> Self {
        let mut set = Self::new();
        set.extend(kinds);
        set
    }
}

impl<T: Kind, const N: usize> From<[T; N]> for KindSet<T> {
    fn from(kinds: [T; N]) -> Self {
        Self::from_iter(kinds)
    }
}

impl<T: Kind> Default for KindSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for KindSet<T> {
    fn clone(&self) -> Self {
        Self {
            bits: self.bits,
            kind: PhantomData,
        }
    }
}

impl<T> PartialEq for KindSet<T> {
    fn eq(&self, other: &Self) -> bool {
        self.bits == other.bits
    }
}

impl<T> Eq for KindSet<T> {}

impl<T: Kind + fmt::Debug> fmt::Debug for KindSet<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self).finish()
    }
}

impl<T: Kind + Serialize> Serialize for KindSet<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self)
    }
}

impl<'de, T: Kind + Deserialize<'de>> Deserialize<'de> for KindSet<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<T>::deserialize(deserializer).map(Self::from_iter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The same operations on both sets give the same contents, order and JSON.
    #[test]
    fn matches_a_btree_set() {
        let mut rng = crate::rng::Rng::new(5);
        let mut bits = KindSet::new();
        let mut tree = BTreeSet::new();
        for step in 0..2_000 {
            let tech = TechId::ALL[rng.range(0, 49) as usize];
            match rng.range(0, 3) {
                0 => assert_eq!(bits.insert(tech), tree.insert(tech)),
                1 => assert_eq!(bits.remove(&tech), tree.remove(&tech)),
                2 if step % 50 == 0 => {
                    bits.retain(|t| *t > tech);
                    tree.retain(|t| *t > tech);
                }
                _ => assert_eq!(bits.contains(&tech), tree.contains(&tech)),
            }
            assert!(bits.iter().eq(tree.iter()));
            assert!(bits.iter().rev().eq(tree.iter().rev()));
            assert_eq!((bits.len(), bits.is_empty()), (tree.len(), tree.is_empty()));
        }
        let all = KindSet::from(TechId::ALL);
        let json = serde_json::to_string(&all).unwrap();
        assert_eq!(
            json,
            serde_json::to_string(&BTreeSet::from(TechId::ALL)).unwrap()
        );
        assert_eq!(serde_json::from_str::<KindSet<TechId>>(&json).unwrap(), all);
    }

    #[test]
    fn holds_retired_buildings() {
        let mut held = KindSet::from(BuildingKind::ALL);
        assert!(held.insert(BuildingKind::Castle) && held.insert(BuildingKind::StarFort));
        assert_eq!(held.iter().max(), Some(&BuildingKind::KennedySpaceCenter));
        assert_eq!(held.len(), BuildingKind::KINDS.len());
    }

    #[test]
    fn has_building_matches_data() {
        let empty: KindSet<BuildingKind> = KindSet::new();
        for &req in BuildingKind::KINDS {
            assert_eq!(
                empty.has_building(req),
                crate::data::has_building(&empty, req)
            );
        }
        for &built in BuildingKind::KINDS {
            let set = KindSet::from([built]);
            for &req in BuildingKind::KINDS {
                assert_eq!(
                    set.has_building(req),
                    crate::data::has_building(&set, req),
                    "mismatch for built={built:?}, req={req:?}"
                );
            }
        }
    }
}
