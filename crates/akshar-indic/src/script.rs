//! The nine scripts Akshar shapes. Their main Unicode blocks are contiguous,
//! 128 code points each, from U+0900 (Devanagari) to U+0D7F (Malayalam).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Script {
    Devanagari,
    Bengali,
    Gurmukhi,
    Gujarati,
    Oriya,
    Tamil,
    Telugu,
    Kannada,
    Malayalam,
}

impl Script {
    /// In Unicode block order.
    pub const ALL: [Script; 9] = [
        Script::Devanagari,
        Script::Bengali,
        Script::Gurmukhi,
        Script::Gujarati,
        Script::Oriya,
        Script::Tamil,
        Script::Telugu,
        Script::Kannada,
        Script::Malayalam,
    ];

    /// First and last code point of the script's main Unicode block.
    pub fn block(self) -> (u32, u32) {
        let start = 0x0900 + 0x80 * self as u32;
        (start, start + 0x7F)
    }

    /// The script whose main block holds `c`, if any.
    pub fn of(c: char) -> Option<Script> {
        let code = u32::from(c);
        Script::ALL.into_iter().find(|s| {
            let (lo, hi) = s.block();
            (lo..=hi).contains(&code)
        })
    }

    /// OpenType script tag for the current ("version 2") shaping model.
    pub fn ot_tag(self) -> [u8; 4] {
        *match self {
            Script::Devanagari => b"dev2",
            Script::Bengali => b"bng2",
            Script::Gurmukhi => b"gur2",
            Script::Gujarati => b"gjr2",
            Script::Oriya => b"ory2",
            Script::Tamil => b"tml2",
            Script::Telugu => b"tel2",
            Script::Kannada => b"knd2",
            Script::Malayalam => b"mlm2",
        }
    }

    /// ISO 15924 code, also used on the command line.
    pub fn iso15924(self) -> &'static str {
        match self {
            Script::Devanagari => "Deva",
            Script::Bengali => "Beng",
            Script::Gurmukhi => "Guru",
            Script::Gujarati => "Gujr",
            Script::Oriya => "Orya",
            Script::Tamil => "Taml",
            Script::Telugu => "Telu",
            Script::Kannada => "Knda",
            Script::Malayalam => "Mlym",
        }
    }

    /// Looks a script up by ISO 15924 code, ignoring case.
    pub fn from_iso15924(code: &str) -> Option<Script> {
        Script::ALL
            .into_iter()
            .find(|s| s.iso15924().eq_ignore_ascii_case(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_the_unicode_blocks() {
        assert_eq!(Script::Devanagari.block(), (0x0900, 0x097F));
        assert_eq!(Script::Tamil.block(), (0x0B80, 0x0BFF));
        assert_eq!(Script::Malayalam.block(), (0x0D00, 0x0D7F));
    }

    #[test]
    fn finds_the_script_of_a_character() {
        assert_eq!(Script::of('क'), Some(Script::Devanagari));
        assert_eq!(Script::of('ক'), Some(Script::Bengali));
        assert_eq!(Script::of('க'), Some(Script::Tamil));
        assert_eq!(Script::of('ക'), Some(Script::Malayalam));
        assert_eq!(Script::of('A'), None);
    }

    #[test]
    fn codes_round_trip() {
        for s in Script::ALL {
            assert_eq!(Script::from_iso15924(s.iso15924()), Some(s));
        }
        assert_eq!(Script::from_iso15924("deva"), Some(Script::Devanagari));
        assert_eq!(Script::Devanagari.ot_tag(), *b"dev2");
    }
}
