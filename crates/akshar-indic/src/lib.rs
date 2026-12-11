//! Indic script data and syllable splitting for Akshar.
//!
//! The shaper works one syllable at a time: it splits text into syllables,
//! then reorders and substitutes glyphs inside each one. This crate holds the
//! character data and the splitter. Devanagari comes first; the other eight
//! scripts follow the same structure.

pub mod devanagari;
pub mod script;
pub mod syllable;
