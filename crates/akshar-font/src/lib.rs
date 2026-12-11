//! OpenType font reader for Akshar.
//!
//! Written from the public OpenType specification. Reads borrow from the font
//! bytes and never copy them. Every read is bounds-checked.
//!
//! Supported so far: the table directory and `cmap` (formats 4 and 12). Next:
//! `head`, `hhea`, `hmtx`, `maxp`, `glyf`/`loca`, `GDEF`, `GSUB` and `GPOS`.

mod cmap;
mod reader;

use std::fmt;

pub use cmap::Cmap;
pub use reader::Reader;

/// A four-byte table tag, such as `*b"cmap"`.
pub type Tag = [u8; 4];

const TRUETYPE: u32 = 0x0001_0000;
const CFF: u32 = 0x4F54_544F; // 'OTTO'
const APPLE_TRUETYPE: u32 = 0x7472_7565; // 'true'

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
        let mut r = Reader::new(data);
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
            let end = record.offset as usize + record.length as usize;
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

    #[test]
    fn errors_read_well() {
        let msg = Error::MissingTable(*b"GSUB").to_string();
        assert_eq!(msg, "font has no 'GSUB' table");
    }
}
