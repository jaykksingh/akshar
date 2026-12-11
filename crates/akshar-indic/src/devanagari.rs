//! Devanagari character data.
//!
//! This first table is written by hand from the Unicode Devanagari chart. In
//! session 1 it is replaced by tables generated from Unicode's
//! IndicSyllabicCategory.txt and IndicPositionalCategory.txt, and this file's
//! tests become a cross-check of the generated tables.

/// The role a character plays in a syllable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Consonant,
    /// Independent vowel letter.
    Vowel,
    /// Dependent vowel sign (matra).
    VowelSign,
    Nukta,
    /// Virama (halant): suppresses the inherent vowel and joins consonants.
    Virama,
    /// Candrabindu or anusvara.
    Bindu,
    Visarga,
    Avagraha,
    /// Vedic stress and accent marks.
    Cantillation,
    Zwj,
    Zwnj,
    /// A base that marks may attach to on their own: dotted circle, no-break space.
    Placeholder,
    Number,
    Punctuation,
    Other,
}

/// Where a vowel sign sits relative to its consonant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatraPosition {
    /// Drawn before the consonant, though typed after it (e.g. the i sign).
    PreBase,
    AboveBase,
    BelowBase,
    PostBase,
}

pub const RA: char = '\u{0930}';
pub const VIRAMA: char = '\u{094D}';
pub const NUKTA: char = '\u{093C}';
pub const DOTTED_CIRCLE: char = '\u{25CC}';

pub fn category(c: char) -> Category {
    use Category::*;
    match u32::from(c) {
        0x0900..=0x0902 => Bindu,
        0x0903 => Visarga,
        0x0904..=0x0914 | 0x0960 | 0x0961 | 0x0972..=0x0977 => Vowel,
        0x0915..=0x0939 | 0x0958..=0x095F | 0x0978..=0x097F => Consonant,
        0x093A | 0x093B | 0x093E..=0x094C | 0x094E | 0x094F => VowelSign,
        0x0955..=0x0957 | 0x0962 | 0x0963 => VowelSign,
        0x093C => Nukta,
        0x093D => Avagraha,
        0x094D => Virama,
        0x0951..=0x0954 => Cantillation,
        0x0964 | 0x0965 | 0x0970 => Punctuation,
        0x0966..=0x096F => Number,
        0x200C => Zwnj,
        0x200D => Zwj,
        0x00A0 | 0x25CC => Placeholder,
        _ => Other,
    }
}

/// Position of a vowel sign; `None` for anything that is not one.
pub fn matra_position(c: char) -> Option<MatraPosition> {
    use MatraPosition::*;
    Some(match u32::from(c) {
        0x093F | 0x094E => PreBase,
        0x093A | 0x0945..=0x0948 | 0x0955 => AboveBase,
        0x0941..=0x0944 | 0x0956 | 0x0957 | 0x0962 | 0x0963 => BelowBase,
        0x093B | 0x093E | 0x0940 | 0x0949..=0x094C | 0x094F => PostBase,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> impl Iterator<Item = char> {
        (0x0900..=0x097F).filter_map(char::from_u32)
    }

    #[test]
    fn every_vowel_sign_has_a_position_and_nothing_else_does() {
        for c in block() {
            let is_sign = category(c) == Category::VowelSign;
            assert_eq!(
                matra_position(c).is_some(),
                is_sign,
                "U+{:04X}",
                u32::from(c)
            );
        }
    }

    #[test]
    fn known_characters() {
        assert_eq!(category('क'), Category::Consonant);
        assert_eq!(category(RA), Category::Consonant);
        assert_eq!(category('अ'), Category::Vowel);
        assert_eq!(category('ि'), Category::VowelSign);
        assert_eq!(category(VIRAMA), Category::Virama);
        assert_eq!(category(NUKTA), Category::Nukta);
        assert_eq!(category('ं'), Category::Bindu);
        assert_eq!(category('।'), Category::Punctuation);
        assert_eq!(category('५'), Category::Number);
        assert_eq!(category(DOTTED_CIRCLE), Category::Placeholder);
        assert_eq!(category('A'), Category::Other);
    }

    #[test]
    fn the_i_sign_is_drawn_before_its_consonant() {
        assert_eq!(matra_position('ि'), Some(MatraPosition::PreBase));
        assert_eq!(matra_position('ी'), Some(MatraPosition::PostBase));
        assert_eq!(matra_position('ु'), Some(MatraPosition::BelowBase));
        assert_eq!(matra_position('े'), Some(MatraPosition::AboveBase));
    }
}
