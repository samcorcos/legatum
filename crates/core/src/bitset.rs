use serde::{Deserialize, Serialize};

/// Fixed-size bit set, used for per-player explored tiles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BitSet {
    len: usize,
    words: Vec<u64>,
}

impl BitSet {
    pub fn new(len: usize) -> Self {
        Self {
            len,
            words: vec![0; len.div_ceil(64)],
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Serde can construct storage that does not match the declared bit count.
    /// Check this before accepting an untrusted save or reading any of its bits.
    pub fn has_valid_storage(&self) -> bool {
        self.words.len() == self.len.div_ceil(64)
    }

    #[inline]
    pub fn get(&self, i: usize) -> bool {
        i < self.len && self.words[i / 64] & (1 << (i % 64)) != 0
    }

    #[inline]
    pub fn set(&mut self, i: usize) {
        if i < self.len {
            self.words[i / 64] |= 1 << (i % 64);
        }
    }

    /// Set indices in ascending order, excluding padding beyond the logical length.
    pub fn iter_ones(&self) -> impl Iterator<Item = usize> + '_ {
        self.words
            .iter()
            .enumerate()
            .flat_map(|(word_index, &word)| {
                let mut remaining = word;
                std::iter::from_fn(move || {
                    if remaining == 0 {
                        return None;
                    }
                    let bit = remaining.trailing_zeros() as usize;
                    remaining &= remaining - 1;
                    Some(word_index * 64 + bit)
                })
            })
            .take_while(|&i| i < self.len)
    }

    /// Set indices in `self` that are not set in `other`, in ascending order.
    pub fn iter_ones_not_in<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = usize> + 'a {
        self.words
            .iter()
            .enumerate()
            .flat_map(move |(word_index, &word)| {
                let mask = other.words.get(word_index).copied().unwrap_or(0);
                let mut remaining = word & !mask;
                std::iter::from_fn(move || {
                    if remaining == 0 {
                        return None;
                    }
                    let bit = remaining.trailing_zeros() as usize;
                    remaining &= remaining - 1;
                    Some(word_index * 64 + bit)
                })
            })
            .take_while(|&i| i < self.len)
    }

    pub fn count(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    /// Set every bit that is set in `other` (ignoring padding bits beyond `self.len` or `other.len`).
    pub fn union_with(&mut self, other: &Self) {
        let common_bits = self.len.min(other.len);
        if common_bits == 0 {
            return;
        }
        let full_words = common_bits / 64;
        for (dst, &src) in self.words[..full_words]
            .iter_mut()
            .zip(&other.words[..full_words])
        {
            *dst |= src;
        }
        let rem = common_bits % 64;
        if rem != 0 {
            let mask = (1u64 << rem) - 1;
            self.words[full_words] |= other.words[full_words] & mask;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BitSet;
    use crate::rng::Rng;

    #[test]
    fn set_bit_iteration_matches_get_across_word_boundaries_and_padding() {
        for len in [0, 1, 2, 63, 64, 65, 127, 128, 129, 1536, 3168] {
            for seed in 0..8 {
                let mut bits = BitSet::new(len);
                let mut rng = Rng::derive(seed, &[len as u64, 0xB13]);
                for i in 0..len {
                    if seed == 0 || (seed != 1 && rng.chance(35)) {
                        bits.set(i);
                    }
                }
                bits.set(len); // Out-of-range sets still do nothing.
                let before = serde_json::to_vec(&bits).unwrap();
                let expected: Vec<_> = (0..len).filter(|&i| bits.get(i)).collect();
                assert_eq!(bits.iter_ones().collect::<Vec<_>>(), expected);
                assert_eq!(bits.iter_ones().count(), bits.count());
                assert_eq!(serde_json::to_vec(&bits).unwrap(), before);
            }
        }
        // Deserialization can carry set padding. The iterator must agree with get,
        // which ignores it, without normalizing or changing the serialized words.
        let bits: BitSet = serde_json::from_str(
            r#"{"len":65,"words":[9223372036854775809,18446744073709551615]}"#,
        )
        .unwrap();
        assert_eq!(bits.iter_ones().collect::<Vec<_>>(), vec![0, 63, 64]);
    }

    #[test]
    fn union_with_matches_iter_ones_and_ignores_padding() {
        for len in [0, 1, 63, 64, 65, 129, 3168] {
            let mut a = BitSet::new(len);
            let mut b = BitSet::new(len);
            let mut rng = Rng::derive(len as u64, &[0x901]);
            for i in 0..len {
                if rng.chance(30) {
                    a.set(i);
                }
                if rng.chance(30) {
                    b.set(i);
                }
            }
            let mut expected = a.clone();
            for i in b.iter_ones() {
                expected.set(i);
            }
            a.union_with(&b);
            assert_eq!(a, expected);
        }
    }

    #[test]
    fn iter_ones_not_in_matches_difference_across_word_boundaries_and_padding() {
        for len in [0, 1, 63, 64, 65, 128, 129, 3168] {
            let mut a = BitSet::new(len);
            let mut b = BitSet::new(len);
            let mut rng = Rng::derive(len as u64, &[0xD1FF]);
            for i in 0..len {
                if rng.chance(40) {
                    a.set(i);
                }
                if rng.chance(40) {
                    b.set(i);
                }
            }
            let expected: Vec<usize> = (0..len).filter(|&i| a.get(i) && !b.get(i)).collect();
            assert_eq!(a.iter_ones_not_in(&b).collect::<Vec<_>>(), expected);
        }
        // Padding bits beyond `len` must never leak even when `other` has zeroed padding.
        let padded: BitSet = serde_json::from_str(
            r#"{"len":65,"words":[9223372036854775809,18446744073709551615]}"#,
        )
        .unwrap();
        let mut mask = BitSet::new(65);
        mask.set(63);
        assert_eq!(
            padded.iter_ones_not_in(&mask).collect::<Vec<_>>(),
            vec![0, 64]
        );
    }
}
