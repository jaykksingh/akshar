//! Splits Devanagari text into syllables, following the OpenType Indic
//! syllable structure in simplified form:
//!
//! ```text
//! consonant syllable  { C [N] H [ZWJ|ZWNJ] } C [N] ( H [ZWJ|ZWNJ] | {M [N]} ) {SM} {A}
//! vowel syllable      V [N] {M [N]} {SM} {A}
//! standalone          placeholder [N] ( H | {M [N]} ) {SM} {A}
//! broken              a mark with no base; the shaper inserts a dotted circle
//! ```
//!
//! C consonant, N nukta, H virama, M vowel sign, SM bindu or visarga,
//! A cantillation mark, V independent vowel. Reph and the rarer forms (a
//! virama after a vowel sign, vowel-based conjuncts) are added in session 2,
//! measured against HarfBuzz's test files.

use crate::devanagari::{category, Category};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyllableKind {
    Consonant,
    Vowel,
    Standalone,
    Broken,
    NonIndic,
}

/// A syllable as a half-open range of indices into the character slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Syllable {
    pub start: usize,
    pub end: usize,
    pub kind: SyllableKind,
}

pub fn syllables(text: &[char]) -> Vec<Syllable> {
    let cats: Vec<Category> = text.iter().map(|&c| category(c)).collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < cats.len() {
        let (end, kind) = next(&cats, start);
        out.push(Syllable { start, end, kind });
        start = end;
    }
    out
}

fn is(cats: &[Category], i: usize, c: Category) -> bool {
    cats.get(i) == Some(&c)
}

fn is_joiner(cats: &[Category], i: usize) -> bool {
    is(cats, i, Category::Zwj) || is(cats, i, Category::Zwnj)
}

fn next(cats: &[Category], start: usize) -> (usize, SyllableKind) {
    use Category::*;
    match cats[start] {
        Consonant => {
            let (i, ends_in_virama) = consonant_cluster(cats, start);
            (marks(cats, i, !ends_in_virama), SyllableKind::Consonant)
        }
        Vowel => {
            let i = skip_nukta(cats, start + 1);
            (marks(cats, i, true), SyllableKind::Vowel)
        }
        Placeholder => {
            let i = skip_nukta(cats, start + 1);
            let end = if is(cats, i, Virama) {
                marks(cats, i + 1, false)
            } else {
                marks(cats, i, true)
            };
            (end, SyllableKind::Standalone)
        }
        Nukta | VowelSign | Virama | Bindu | Visarga | Cantillation => {
            let i = skip_nukta(cats, start);
            let end = if is(cats, i, Virama) {
                marks(cats, i + 1, false)
            } else {
                marks(cats, i, true)
            };
            (end.max(start + 1), SyllableKind::Broken)
        }
        Avagraha | Zwj | Zwnj | Number | Punctuation | Other => (start + 1, SyllableKind::NonIndic),
    }
}

fn skip_nukta(cats: &[Category], i: usize) -> usize {
    if is(cats, i, Category::Nukta) {
        i + 1
    } else {
        i
    }
}

/// Consonants joined by viramas, starting at a consonant. Returns the index
/// just past the cluster, and whether it ends in a virama (a dead consonant).
fn consonant_cluster(cats: &[Category], start: usize) -> (usize, bool) {
    let mut i = start;
    loop {
        i = skip_nukta(cats, i + 1);
        if !is(cats, i, Category::Virama) {
            return (i, false);
        }
        i += 1;
        if is_joiner(cats, i) {
            i += 1;
        }
        if !is(cats, i, Category::Consonant) {
            return (i, true);
        }
    }
}

/// Vowel signs (each optionally followed by a nukta) if allowed, then bindu,
/// visarga and cantillation marks.
fn marks(cats: &[Category], mut i: usize, allow_vowel_signs: bool) -> usize {
    if allow_vowel_signs {
        while is(cats, i, Category::VowelSign) {
            i = skip_nukta(cats, i + 1);
        }
    }
    while matches!(
        cats.get(i),
        Some(Category::Bindu | Category::Visarga | Category::Cantillation)
    ) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use SyllableKind::*;

    fn split(s: &str) -> Vec<(String, SyllableKind)> {
        let chars: Vec<char> = s.chars().collect();
        syllables(&chars)
            .into_iter()
            .map(|syl| (chars[syl.start..syl.end].iter().collect(), syl.kind))
            .collect()
    }

    fn kinds(s: &str) -> Vec<SyllableKind> {
        split(s).into_iter().map(|(_, k)| k).collect()
    }

    #[test]
    fn splits_a_word_into_syllables() {
        let parts: Vec<String> = split("नमस्ते").into_iter().map(|(s, _)| s).collect();
        assert_eq!(parts, vec!["न", "म", "स्ते"]);
    }

    #[test]
    fn conjuncts_stay_in_one_syllable() {
        assert_eq!(kinds("क्षि"), vec![Consonant]);
        assert_eq!(kinds("र्म"), vec![Consonant]); // reph + MA
        assert_eq!(kinds("स्त्र"), vec![Consonant]);
        assert_eq!(kinds("क्\u{200D}ष"), vec![Consonant]); // explicit half form
    }

    #[test]
    fn dead_consonant_and_marks() {
        assert_eq!(kinds("क्"), vec![Consonant]);
        assert_eq!(kinds("कि़"), vec![Consonant]); // vowel sign + nukta
        assert_eq!(kinds("कं"), vec![Consonant]);
        assert_eq!(kinds("अं"), vec![Vowel]);
        assert_eq!(kinds("\u{25CC}ि"), vec![Standalone]);
    }

    #[test]
    fn marks_without_a_base_are_broken() {
        assert_eq!(kinds("ि"), vec![Broken]);
        assert_eq!(kinds("्क"), vec![Broken, Consonant]);
        assert_eq!(kinds("क््"), vec![Consonant, Broken]);
        assert_eq!(kinds("क्ि"), vec![Consonant, Broken]);
    }

    #[test]
    fn other_text_passes_through() {
        assert_eq!(kinds("a क।"), vec![NonIndic, NonIndic, Consonant, NonIndic]);
    }

    #[test]
    fn syllables_cover_the_text_exactly() {
        let chars: Vec<char> = "हिन्दी में स्वागत है।".chars().collect();
        let syls = syllables(&chars);
        assert_eq!(syls.first().map(|s| s.start), Some(0));
        assert_eq!(syls.last().map(|s| s.end), Some(chars.len()));
        for pair in syls.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
            assert!(pair[0].start < pair[0].end);
        }
    }
}
