//! Devanagari shaping and glyph drawing for Akshar.
//!
//! `Shaper::shape` turns text into positioned glyphs with a real OpenType
//! font: it splits the text into syllables, maps characters to glyphs,
//! reorders each syllable, applies the font's `GSUB` features in the order
//! the Devanagari shaping specification sets, and positions marks with
//! `GPOS`. `svg::render` draws the result from the glyph outlines.
//!
//! Only Devanagari is shaped so far; other text maps one character to one
//! glyph and gets the font's general features.

mod deva;
pub mod svg;

use std::cell::RefCell;
use std::collections::HashMap;

use akshar_font::{Cmap, Error, Font, Glyph, Gpos, Gsub, Hmtx};

pub use deva::SCRIPT_TAGS;

/// A font prepared for shaping.
pub struct Shaper<'a> {
    pub(crate) font: Font<'a>,
    pub(crate) cmap: Cmap<'a>,
    pub(crate) hmtx: Hmtx<'a>,
    pub(crate) gsub: Option<Gsub<'a>>,
    pub(crate) gpos: Option<Gpos<'a>>,
    /// Whether a consonant has a below-base or post-base form, by character.
    pub(crate) form_cache: RefCell<HashMap<char, bool>>,
}

impl<'a> Shaper<'a> {
    pub fn new(font: Font<'a>) -> Result<Self, Error> {
        Ok(Shaper {
            cmap: font.cmap()?,
            hmtx: font.hmtx()?,
            gsub: font.gsub()?,
            gpos: font.gpos()?,
            font,
            form_cache: RefCell::new(HashMap::new()),
        })
    }

    pub fn font(&self) -> &Font<'a> {
        &self.font
    }

    /// Shape `text` into glyphs with advances and offsets in font units.
    /// Clusters are character indices into `text`.
    pub fn shape(&self, text: &str) -> Vec<Glyph> {
        deva::shape(self, text)
    }
}

/// Format glyphs the way `hb-shape --no-glyph-names` prints them:
/// `[gid=cluster@x,y+advance|...]`. An offset appears only when it is not
/// zero, and a vertical advance only when it is not zero.
pub fn format_glyphs(glyphs: &[Glyph]) -> String {
    let parts: Vec<String> = glyphs
        .iter()
        .map(|g| {
            let mut s = format!("{}={}", g.gid, g.cluster);
            if g.x_offset != 0 || g.y_offset != 0 {
                s.push_str(&format!("@{},{}", g.x_offset, g.y_offset));
            }
            s.push_str(&format!("+{}", g.x_advance));
            if g.y_advance != 0 {
                s.push_str(&format!(",{}", g.y_advance));
            }
            s
        })
        .collect();
    format!("[{}]", parts.join("|"))
}
