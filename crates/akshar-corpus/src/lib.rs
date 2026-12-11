//! Test words from a seeded syllable grammar.
//!
//! The shaping corpus is generated rather than taken from published text, so
//! it carries no third-party licence and can aim straight at the hard cases.
//! A corpus mixes three parts:
//!
//! - **common**: words of one to four syllables, weighted toward ordinary
//!   spellings;
//! - **clusters**: an exhaustive walk over every consonant pair joined by a
//!   virama, with and without each vowel sign, then every consonant triple;
//! - **invalid**: sequences that break the syllable rules, where a shaper must
//!   fall back to a dotted circle.
//!
//! Same seed, same words. Devanagari first; the other scripts follow.

/// SplitMix64: a small seedable generator, identical on every platform.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n)`. Panics if `n` is zero.
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "below(0)");
        (self.next_u64() % n as u64) as usize
    }

    /// True with probability `percent` / 100.
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

/// Which part of the corpus a word came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Common,
    Cluster,
    Invalid,
}

const VIRAMA: char = '\u{094D}';
const NUKTA: char = '\u{093C}';

/// Base consonants KA..HA, leaving out the three precomposed nukta letters.
pub fn consonants() -> Vec<char> {
    (0x0915..=0x0939)
        .filter(|c| ![0x0929, 0x0931, 0x0934].contains(c))
        .filter_map(char::from_u32)
        .collect()
}

/// Vowel signs AA..AU.
pub fn vowel_signs() -> Vec<char> {
    (0x093E..=0x094C).filter_map(char::from_u32).collect()
}

/// Independent vowels A..AU.
pub fn vowels() -> Vec<char> {
    (0x0905..=0x0914).filter_map(char::from_u32).collect()
}

const MODIFIERS: [char; 3] = ['\u{0901}', '\u{0902}', '\u{0903}'];

/// Devanagari word generator.
#[derive(Debug, Clone)]
pub struct Devanagari {
    rng: Rng,
    consonants: Vec<char>,
    vowel_signs: Vec<char>,
    vowels: Vec<char>,
    next_cluster: u64,
}

impl Devanagari {
    pub fn new(seed: u64) -> Self {
        Devanagari {
            rng: Rng::new(seed),
            consonants: consonants(),
            vowel_signs: vowel_signs(),
            vowels: vowels(),
            next_cluster: 0,
        }
    }

    /// The next word: 70% common, 25% clusters, 5% invalid.
    pub fn next_word(&mut self) -> (String, Part) {
        let roll = self.rng.below(100);
        if roll < 70 {
            (self.common_word(), Part::Common)
        } else if roll < 95 {
            let n = self.next_cluster;
            self.next_cluster += 1;
            (self.cluster_word(n), Part::Cluster)
        } else {
            (self.invalid_word(), Part::Invalid)
        }
    }

    pub fn common_word(&mut self) -> String {
        let syllables = 1 + self.rng.below(4);
        let mut w = String::new();
        for _ in 0..syllables {
            if self.rng.chance(15) {
                w.push(self.rng.pick(&self.vowels));
            } else {
                w.push(self.rng.pick(&self.consonants));
                if self.rng.chance(5) {
                    w.push(NUKTA);
                }
                // Up to two more consonants joined by viramas.
                let joined = usize::from(self.rng.chance(25)) + usize::from(self.rng.chance(8));
                for _ in 0..joined {
                    w.push(VIRAMA);
                    w.push(self.rng.pick(&self.consonants));
                }
                if self.rng.chance(65) {
                    w.push(self.rng.pick(&self.vowel_signs));
                }
            }
            if self.rng.chance(10) {
                w.push(self.rng.pick(&MODIFIERS));
            }
        }
        w
    }

    /// Number of distinct cluster words before the walk repeats.
    pub fn cluster_count(&self) -> u64 {
        let c = self.consonants.len() as u64;
        let m = self.vowel_signs.len() as u64;
        c * c * (m + 1) + c * c * c
    }

    /// Cluster word `n`: pairs C+virama+C with each vowel sign (or none),
    /// then triples C+virama+C+virama+C. Wraps around after `cluster_count`.
    pub fn cluster_word(&self, n: u64) -> String {
        let cons = &self.consonants;
        let c = cons.len() as u64;
        let m = self.vowel_signs.len() as u64;
        let pairs = c * c * (m + 1);
        let n = n % self.cluster_count();
        let mut w = String::new();
        if n < pairs {
            let (first, rest) = ((n / (c * (m + 1))) as usize, n % (c * (m + 1)));
            let (second, sign) = ((rest / (m + 1)) as usize, (rest % (m + 1)) as usize);
            w.extend([cons[first], VIRAMA, cons[second]]);
            if sign > 0 {
                w.push(self.vowel_signs[sign - 1]);
            }
        } else {
            let k = n - pairs;
            let a = (k / (c * c)) as usize;
            let b = ((k / c) % c) as usize;
            let d = (k % c) as usize;
            w.extend([cons[a], VIRAMA, cons[b], VIRAMA, cons[d]]);
        }
        w
    }

    /// A sequence that a correct shaper must treat as broken.
    pub fn invalid_word(&mut self) -> String {
        let c = self.rng.pick(&self.consonants);
        let sign = self.rng.pick(&self.vowel_signs);
        // In order: a vowel sign, a virama or a nukta with no base; two
        // viramas in a row; a vowel sign after a dead consonant.
        let chars: Vec<char> = match self.rng.below(5) {
            0 => vec![sign, c],
            1 => vec![VIRAMA, c],
            2 => vec![NUKTA, c],
            3 => vec![c, VIRAMA, VIRAMA],
            _ => vec![c, VIRAMA, sign],
        };
        chars.into_iter().collect()
    }
}

/// `count` words from `seed`, with the part each came from.
pub fn generate(seed: u64, count: usize) -> Vec<(String, Part)> {
    let mut g = Devanagari::new(seed);
    (0..count).map(|_| g.next_word()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use akshar_indic::syllable::{syllables, SyllableKind};

    fn broken(word: &str) -> bool {
        let chars: Vec<char> = word.chars().collect();
        syllables(&chars)
            .iter()
            .any(|s| s.kind == SyllableKind::Broken)
    }

    #[test]
    fn same_seed_same_words() {
        assert_eq!(generate(7, 500), generate(7, 500));
        assert_ne!(generate(7, 500), generate(8, 500));
    }

    #[test]
    fn valid_parts_never_break_and_invalid_ones_always_do() {
        for (word, part) in generate(42, 20_000) {
            match part {
                Part::Invalid => assert!(broken(&word), "{word:?} should be broken"),
                _ => assert!(!broken(&word), "{word:?} should be valid"),
            }
        }
    }

    #[test]
    fn mix_is_roughly_as_specified() {
        let words = generate(1, 10_000);
        let count = |p: Part| words.iter().filter(|(_, q)| *q == p).count();
        assert!((6_500..7_500).contains(&count(Part::Common)));
        assert!((2_000..3_000).contains(&count(Part::Cluster)));
        assert!((300..800).contains(&count(Part::Invalid)));
    }

    #[test]
    fn cluster_walk_is_exhaustive_and_distinct() {
        let g = Devanagari::new(0);
        assert_eq!(consonants().len(), 34);
        assert_eq!(vowel_signs().len(), 15);
        assert_eq!(g.cluster_count(), 34 * 34 * 16 + 34 * 34 * 34);
        let all: std::collections::HashSet<String> =
            (0..g.cluster_count()).map(|n| g.cluster_word(n)).collect();
        assert_eq!(all.len() as u64, g.cluster_count());
        assert_eq!(g.cluster_word(0), "क्क");
        assert_eq!(g.cluster_word(g.cluster_count()), "क्क");
    }

    #[test]
    fn words_stay_inside_the_devanagari_block() {
        for (word, _) in generate(3, 2_000) {
            assert!(word.chars().all(|c| ('\u{0900}'..='\u{097F}').contains(&c)));
        }
    }
}
