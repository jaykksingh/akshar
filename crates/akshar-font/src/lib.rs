//! OpenType font reader for Akshar.
//!
//! Written from the public OpenType specification. Reads borrow from the font
//! bytes and never copy them. Every read is bounds-checked.
//!
//! Supported: the table directory (including TrueType collections), `cmap`
//! (formats 4 and 12), `head`, `hhea`, `maxp`, `hmtx`, TrueType outlines from
//! `glyf`/`loca`, `GDEF`, `GSUB` (lookup types 1 to 6) and `GPOS` (single and
//! pair adjustment, mark to base, mark to ligature, mark to mark). CFF
//! outlines are not read yet.

mod cmap;
mod context;
mod glyf;
mod gpos;
mod gsub;
mod layout;
mod metrics;
mod reader;
mod util;

use std::fmt;

pub use cmap::Cmap;
pub use context::Pass;
pub use glyf::{Outline, Point};
pub use gpos::Gpos;
pub use gsub::Gsub;
pub use layout::{ClassDef, Coverage, Gdef, Glyph, Layout, Lookup, FLAG_IGNORABLE, FLAG_LIGATED};
pub use metrics::{Head, Hhea, Hmtx};
pub use reader::Reader;

/// A four-byte table tag, such as `*b"cmap"`.
pub type Tag = [u8; 4];

const TRUETYPE: u32 = 0x0001_0000;
const CFF: u32 = 0x4F54_544F; // 'OTTO'
const APPLE_TRUETYPE: u32 = 0x7472_7565; // 'true'
const COLLECTION: u32 = 0x7474_6366; // 'ttcf'

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnexpectedEnd,
    UnknownFormat(u32),
    TableOutOfBounds(Tag),
    MissingTable(Tag),
    NoUnicodeCmap,
    UnsupportedCmapFormat(u16),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tag = |t: &Tag| String::from_utf8_lossy(t).into_owned();
        match self {
            Error::UnexpectedEnd => write!(f, "font data ends too early"),
            Error::UnknownFormat(v) => write!(f, "not an OpenType font (version {v:#010x})"),
            Error::TableOutOfBounds(t) => write!(f, "table '{}' lies outside the file", tag(t)),
            Error::MissingTable(t) => write!(f, "font has no '{}' table", tag(t)),
            Error::NoUnicodeCmap => write!(f, "font has no Unicode character map"),
            Error::UnsupportedCmapFormat(n) => write!(f, "cmap format {n} is not supported"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableRecord {
    pub tag: Tag,
    pub checksum: u32,
    pub offset: u32,
    pub length: u32,
}

/// A parsed font file: its table directory, borrowing the font bytes.
#[derive(Debug, Clone)]
pub struct Font<'a> {
    data: &'a [u8],
    tables: Vec<TableRecord>,
}

impl<'a> Font<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, Error> {
        Self::parse_index(data, 0)
    }

    /// Like `parse`, but for a TrueType collection (`.ttc`) picks font
    /// number `index`. A plain font file only has index 0.
    pub fn parse_index(data: &'a [u8], index: u32) -> Result<Self, Error> {
        let mut head = Reader::new(data);
        let start = if head.u32()? == COLLECTION {
            head.skip(4)?; // version
            let count = head.u32()?;
            if index >= count {
                return Err(Error::UnknownFormat(index));
            }
            head.skip(index as usize * 4)?;
            head.u32()? as usize
        } else if index == 0 {
            0
        } else {
            return Err(Error::UnknownFormat(index));
        };
        let mut r = Reader::at(data, start);
        let version = r.u32()?;
        if version != TRUETYPE && version != CFF && version != APPLE_TRUETYPE {
            return Err(Error::UnknownFormat(version));
        }
        let count = r.u16()?;
        r.skip(6)?; // searchRange, entrySelector, rangeShift
        let mut tables = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let record = TableRecord {
                tag: r.tag()?,
                checksum: r.u32()?,
                offset: r.u32()?,
                length: r.u32()?,
            };
            let end = (record.offset as usize).saturating_add(record.length as usize);
            if end > data.len() {
                return Err(Error::TableOutOfBounds(record.tag));
            }
            tables.push(record);
        }
        Ok(Font { data, tables })
    }

    pub fn tables(&self) -> &[TableRecord] {
        &self.tables
    }

    /// The bytes of a table, if the font has it.
    pub fn table(&self, tag: &Tag) -> Option<&'a [u8]> {
        let data: &'a [u8] = self.data;
        let t = self.tables.iter().find(|t| &t.tag == tag)?;
        data.get(t.offset as usize..t.offset as usize + t.length as usize)
    }

    pub fn gdef(&self) -> Option<Gdef<'a>> {
        Gdef::parse(self.table(b"GDEF")?)
    }

    /// The `GSUB` table, if the font has one.
    pub fn gsub(&self) -> Result<Option<Gsub<'a>>, Error> {
        match self.table(b"GSUB") {
            None => Ok(None),
            Some(t) => Ok(Some(Gsub::new(Layout::parse(t, *b"GSUB", 7)?, self.gdef()))),
        }
    }

    /// The `GPOS` table, if the font has one.
    pub fn gpos(&self) -> Result<Option<Gpos<'a>>, Error> {
        match self.table(b"GPOS") {
            None => Ok(None),
            Some(t) => Ok(Some(Gpos::new(Layout::parse(t, *b"GPOS", 9)?, self.gdef()))),
        }
    }

    pub fn cmap(&self) -> Result<Cmap<'a>, Error> {
        let data = self.table(b"cmap").ok_or(Error::MissingTable(*b"cmap"))?;
        Cmap::parse(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmap::tests::{cmap_table, format4_subtable};

    /// A minimal font file holding a single `cmap` table.
    fn font_with_cmap() -> Vec<u8> {
        let f4 = format4_subtable();
        let cmap = cmap_table(&[(3, 1, f4.as_slice())]);
        let mut v = Vec::new();
        v.extend_from_slice(&TRUETYPE.to_be_bytes());
        v.extend_from_slice(&1u16.to_be_bytes());
        v.extend_from_slice(&[0; 6]);
        v.extend_from_slice(b"cmap");
        v.extend_from_slice(&0u32.to_be_bytes()); // checksum
        v.extend_from_slice(&28u32.to_be_bytes()); // offset: 12 + 16
        v.extend_from_slice(&(cmap.len() as u32).to_be_bytes());
        v.extend_from_slice(&cmap);
        v
    }

    #[test]
    fn reads_the_table_directory_and_cmap() {
        let data = font_with_cmap();
        let font = Font::parse(&data).unwrap();
        assert_eq!(font.tables().len(), 1);
        assert_eq!(font.tables()[0].tag, *b"cmap");
        assert!(font.table(b"GSUB").is_none());
        assert_eq!(font.cmap().unwrap().glyph_id('\u{0915}'), Some(10));
    }

    #[test]
    fn rejects_bad_files_without_panicking() {
        let data = font_with_cmap();
        assert_eq!(Font::parse(&data[..3]).unwrap_err(), Error::UnexpectedEnd);
        assert_eq!(
            Font::parse(&data[..40]).unwrap_err(),
            Error::TableOutOfBounds(*b"cmap")
        );
        let mut wrong = data.clone();
        wrong[0] = 9;
        assert!(matches!(Font::parse(&wrong), Err(Error::UnknownFormat(_))));
    }

    /// A font file made of the given tables, written after `prefix` (offsets
    /// count from the start of the whole file, so a collection works too).
    fn build(prefix: &[u8], tables: &[(&Tag, Vec<u8>)]) -> Vec<u8> {
        let dir = 12 + 16 * tables.len();
        let mut v = prefix.to_vec();
        v.extend_from_slice(&TRUETYPE.to_be_bytes());
        v.extend_from_slice(&(tables.len() as u16).to_be_bytes());
        v.extend_from_slice(&[0; 6]);
        let mut offset = prefix.len() + dir;
        for (tag, data) in tables {
            v.extend_from_slice(*tag);
            v.extend_from_slice(&0u32.to_be_bytes());
            v.extend_from_slice(&(offset as u32).to_be_bytes());
            v.extend_from_slice(&(data.len() as u32).to_be_bytes());
            offset += data.len();
        }
        for (_, data) in tables {
            v.extend_from_slice(data);
        }
        v
    }

    fn be(values: &[i32]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|&v| (v as i16).to_be_bytes())
            .collect()
    }

    /// A font with one empty glyph and one triangle, 1000 units per em.
    fn triangle_font() -> Vec<u8> {
        let mut head = vec![0u8; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut maxp = vec![0u8; 6];
        maxp[4..6].copy_from_slice(&2u16.to_be_bytes());
        let mut hhea = vec![0u8; 36];
        hhea[4..6].copy_from_slice(&800i16.to_be_bytes());
        hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
        hhea[34..36].copy_from_slice(&1u16.to_be_bytes());
        // One long metric: glyph 1 shares glyph 0's advance.
        let hmtx = be(&[500, 0]);
        // Glyph 1: one contour of three on-curve points.
        let mut glyf = be(&[1, 0, 0, 100, 80, 2, 0]);
        glyf.extend_from_slice(&[1, 1, 1]);
        glyf.extend_from_slice(&be(&[0, 100, -50, 0, 0, 80]));
        glyf.push(0);
        assert_eq!(glyf.len() % 2, 0);
        let loca = be(&[0, 0, (glyf.len() / 2) as i32]);
        build(
            &[],
            &[
                (b"glyf", glyf),
                (b"head", head),
                (b"hhea", hhea),
                (b"hmtx", hmtx),
                (b"loca", loca),
                (b"maxp", maxp),
            ],
        )
    }

    #[test]
    fn reads_metrics_and_a_simple_outline() {
        let data = triangle_font();
        let font = Font::parse(&data).unwrap();
        assert_eq!(font.head().unwrap().units_per_em, 1000);
        assert_eq!(font.hhea().unwrap().ascender, 800);
        assert_eq!(font.num_glyphs().unwrap(), 2);
        let hmtx = font.hmtx().unwrap();
        assert_eq!(
            (hmtx.advance(0), hmtx.advance(1), hmtx.advance(9)),
            (500, 500, 500)
        );
        assert!(font.outline(0).unwrap().contours.is_empty());
        let pts: Vec<(f32, f32)> = font.outline(1).unwrap().contours[0]
            .iter()
            .map(|p| (p.x, p.y))
            .collect();
        assert_eq!(pts, vec![(0.0, 0.0), (100.0, 0.0), (50.0, 80.0)]);
        assert!(font.outline(77).unwrap().contours.is_empty());
    }

    #[test]
    fn opens_a_font_inside_a_collection() {
        let inner = triangle_font();
        // Rebuild the same tables after a 16-byte collection header.
        let font = Font::parse(&inner).unwrap();
        let tables: Vec<(Tag, Vec<u8>)> = font
            .tables()
            .iter()
            .map(|t| (t.tag, font.table(&t.tag).unwrap().to_vec()))
            .collect();
        let refs: Vec<(&Tag, Vec<u8>)> = tables.iter().map(|(t, d)| (t, d.clone())).collect();
        let mut header = Vec::new();
        header.extend_from_slice(b"ttcf");
        header.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        header.extend_from_slice(&1u32.to_be_bytes());
        header.extend_from_slice(&16u32.to_be_bytes());
        let ttc = build(&header, &refs);
        assert_eq!(Font::parse_index(&ttc, 0).unwrap().num_glyphs().unwrap(), 2);
        assert!(Font::parse_index(&ttc, 1).is_err());
        assert!(Font::parse_index(&inner, 1).is_err());
    }

    #[test]
    fn ligature_lookup_replaces_two_glyphs_with_one() {
        // GSUB with one feature, `liga`, selecting one type 4 lookup that
        // turns glyphs 10, 11 into glyph 20.
        let mut gsub = vec![0, 1, 0, 0];
        gsub.extend_from_slice(&be(&[10, 30, 44]));
        // ScriptList at 10: DFLT -> default language system with feature 0.
        gsub.extend_from_slice(&be(&[1]));
        gsub.extend_from_slice(b"DFLT");
        gsub.extend_from_slice(&be(&[8, 4, 0, 0, 0xFFFFu16 as i32, 1, 0]));
        // FeatureList at 30.
        gsub.extend_from_slice(&be(&[1]));
        gsub.extend_from_slice(b"liga");
        gsub.extend_from_slice(&be(&[8, 0, 1, 0]));
        // LookupList at 44: one lookup of type 4 with one subtable.
        gsub.extend_from_slice(&be(&[1, 4, 4, 0, 1, 8]));
        // Subtable: coverage {10}, one set with one ligature 10 11 -> 20.
        gsub.extend_from_slice(&be(&[1, 8, 1, 14, 1, 1, 10, 1, 4, 20, 2, 11]));
        let data = build(&[], &[(b"GSUB", gsub)]);
        let font = Font::parse(&data).unwrap();
        let gsub = font.gsub().unwrap().unwrap();
        let lookups = gsub.layout().feature_lookups(&[*b"dev2"], b"liga");
        assert_eq!(lookups, vec![0]);
        let glyph = |gid, cluster| Glyph {
            gid,
            cluster,
            mask: 1,
            ..Glyph::default()
        };
        let mut buf = vec![glyph(10, 0), glyph(11, 1), glyph(12, 2)];
        let pass = Pass {
            mask: 1,
            per_syllable: false,
        };
        gsub.apply_lookup(0, &mut buf, pass);
        let gids: Vec<u16> = buf.iter().map(|g| g.gid).collect();
        assert_eq!(gids, vec![20, 12]);
        assert_eq!(buf[0].cluster, 0);
        assert!(buf[0].flags & FLAG_LIGATED != 0);
        // Out of order glyphs do not match.
        let mut other = vec![glyph(11, 0), glyph(10, 1)];
        gsub.apply_lookup(0, &mut other, pass);
        assert_eq!(other.len(), 2);
    }

    #[test]
    fn coverage_and_class_tables_answer_for_both_formats() {
        let f1 = be(&[1, 3, 4, 9, 30]);
        let c1 = Coverage::at(&f1, 0).unwrap();
        assert_eq!((c1.index(9), c1.index(5)), (Some(1), None));
        let f2 = be(&[2, 2, 10, 12, 0, 20, 21, 3]);
        let c2 = Coverage::at(&f2, 0).unwrap();
        assert_eq!(
            (c2.index(11), c2.index(21), c2.index(13)),
            (Some(1), Some(4), None)
        );
        let k1 = be(&[1, 5, 2, 7, 8]);
        let cd1 = ClassDef::at(&k1, 0).unwrap();
        assert_eq!(
            (cd1.class(5), cd1.class(6), cd1.class(4), cd1.class(9)),
            (7, 8, 0, 0)
        );
        let k2 = be(&[2, 1, 10, 20, 3]);
        let cd2 = ClassDef::at(&k2, 0).unwrap();
        assert_eq!((cd2.class(15), cd2.class(21)), (3, 0));
    }

    #[test]
    fn errors_read_well() {
        let msg = Error::MissingTable(*b"GSUB").to_string();
        assert_eq!(msg, "font has no 'GSUB' table");
    }
}
