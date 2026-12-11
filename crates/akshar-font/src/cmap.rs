//! The `cmap` table: Unicode code point to glyph ID.
//!
//! Supports format 4 (Basic Multilingual Plane) and format 12 (full Unicode),
//! which together cover the Noto fonts. Preferred subtables, best first:
//! Windows full Unicode (3, 10), Unicode full (0, 4 / 0, 6), Unicode BMP (0, 3),
//! Windows BMP (3, 1), then any other Unicode-platform subtable.

use crate::reader::Reader;
use crate::Error;

#[derive(Debug, Clone, Copy)]
pub struct Cmap<'a> {
    subtable: Subtable<'a>,
}

#[derive(Debug, Clone, Copy)]
enum Subtable<'a> {
    Format4(&'a [u8]),
    Format12(&'a [u8]),
}

impl<'a> Cmap<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, Error> {
        let mut r = Reader::new(data);
        let _version = r.u16()?;
        let records = r.u16()?;
        let mut best: Option<(u8, usize)> = None;
        for _ in 0..records {
            let platform = r.u16()?;
            let encoding = r.u16()?;
            let offset = r.u32()? as usize;
            let rank = match (platform, encoding) {
                (3, 10) => 0,
                (0, 4) | (0, 6) => 1,
                (0, 3) => 2,
                (3, 1) => 3,
                (0, _) => 4,
                _ => continue,
            };
            let better = match best {
                None => true,
                Some((b, _)) => rank < b,
            };
            if better {
                best = Some((rank, offset));
            }
        }
        let (_, offset) = best.ok_or(Error::NoUnicodeCmap)?;
        let sub = data.get(offset..).ok_or(Error::UnexpectedEnd)?;
        let subtable = match Reader::new(sub).u16()? {
            4 => Subtable::Format4(sub),
            12 => Subtable::Format12(sub),
            other => return Err(Error::UnsupportedCmapFormat(other)),
        };
        Ok(Cmap { subtable })
    }

    /// The glyph for `c`, or `None` if the font has none (glyph 0, `.notdef`).
    pub fn glyph_id(&self, c: char) -> Option<u16> {
        let code = u32::from(c);
        let found = match self.subtable {
            Subtable::Format4(d) => format4(d, code),
            Subtable::Format12(d) => format12(d, code),
        };
        found.ok().flatten()
    }

    /// The subtable format in use: 4 or 12.
    pub fn format(&self) -> u16 {
        match self.subtable {
            Subtable::Format4(_) => 4,
            Subtable::Format12(_) => 12,
        }
    }
}

fn u16_at(data: &[u8], pos: usize) -> Result<u16, Error> {
    Reader::at(data, pos).u16()
}

fn format4(d: &[u8], code: u32) -> Result<Option<u16>, Error> {
    if code > 0xFFFF {
        return Ok(None);
    }
    let seg_count = usize::from(u16_at(d, 6)? / 2);
    let ends = 14;
    let starts = ends + 2 * seg_count + 2; // skip reservedPad
    let deltas = starts + 2 * seg_count;
    let range_offsets = deltas + 2 * seg_count;

    for i in 0..seg_count {
        let end = u32::from(u16_at(d, ends + 2 * i)?);
        if end < code {
            continue;
        }
        let start = u32::from(u16_at(d, starts + 2 * i)?);
        if start > code {
            return Ok(None);
        }
        let delta = u16_at(d, deltas + 2 * i)?;
        let range_offset = usize::from(u16_at(d, range_offsets + 2 * i)?);
        let glyph = if range_offset == 0 {
            (code as u16).wrapping_add(delta)
        } else {
            let pos = range_offsets + 2 * i + range_offset + 2 * (code - start) as usize;
            match u16_at(d, pos)? {
                0 => 0,
                g => g.wrapping_add(delta),
            }
        };
        return Ok((glyph != 0).then_some(glyph));
    }
    Ok(None)
}

fn format12(d: &[u8], code: u32) -> Result<Option<u16>, Error> {
    let groups = Reader::at(d, 12).u32()? as usize;
    let (mut lo, mut hi) = (0usize, groups);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let mut group = Reader::at(d, 16 + 12 * mid);
        let start = group.u32()?;
        let end = group.u32()?;
        let first_glyph = group.u32()?;
        if code < start {
            hi = mid;
        } else if code > end {
            lo = mid + 1;
        } else {
            let glyph = first_glyph
                .checked_add(code - start)
                .and_then(|g| u16::try_from(g).ok());
            return Ok(glyph.filter(|&g| g != 0));
        }
    }
    Ok(None)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn put16(v: &mut Vec<u8>, x: u16) {
        v.extend_from_slice(&x.to_be_bytes());
    }

    fn put32(v: &mut Vec<u8>, x: u32) {
        v.extend_from_slice(&x.to_be_bytes());
    }

    /// Format 4: 'A' via the glyph array (glyph 5), 'B' unmapped,
    /// Devanagari KA..HA via delta (glyph 10 onwards).
    pub(crate) fn format4_subtable() -> Vec<u8> {
        let ends: [u16; 3] = [0x0042, 0x0939, 0xFFFF];
        let starts: [u16; 3] = [0x0041, 0x0915, 0xFFFF];
        let deltas = [0u16, 10u16.wrapping_sub(0x0915), 1];
        // From idRangeOffset[0] to glyphIdArray[0] is three u16 entries.
        let range_offsets = [6u16, 0, 0];
        let glyph_array = [5u16, 0];

        let mut v = Vec::new();
        put16(&mut v, 4); // format
        put16(&mut v, 0); // length, unused here
        put16(&mut v, 0); // language
        put16(&mut v, 6); // segCountX2
        put16(&mut v, 0); // searchRange
        put16(&mut v, 0); // entrySelector
        put16(&mut v, 0); // rangeShift
        ends.iter().for_each(|&x| put16(&mut v, x));
        put16(&mut v, 0); // reservedPad
        starts.iter().for_each(|&x| put16(&mut v, x));
        deltas.iter().for_each(|&x| put16(&mut v, x));
        range_offsets.iter().for_each(|&x| put16(&mut v, x));
        glyph_array.iter().for_each(|&x| put16(&mut v, x));
        v
    }

    /// Format 12: KA..HA from glyph 10, and three emoji from glyph 100.
    pub(crate) fn format12_subtable() -> Vec<u8> {
        let groups: [(u32, u32, u32); 2] = [(0x0915, 0x0939, 10), (0x1F600, 0x1F602, 100)];
        let mut v = Vec::new();
        put16(&mut v, 12);
        put16(&mut v, 0);
        put32(&mut v, 0); // length, unused here
        put32(&mut v, 0); // language
        put32(&mut v, groups.len() as u32);
        for (start, end, glyph) in groups {
            put32(&mut v, start);
            put32(&mut v, end);
            put32(&mut v, glyph);
        }
        v
    }

    /// A `cmap` table holding the given (platform, encoding, subtable) records.
    pub(crate) fn cmap_table(records: &[(u16, u16, &[u8])]) -> Vec<u8> {
        let mut v = Vec::new();
        put16(&mut v, 0);
        put16(&mut v, records.len() as u16);
        let mut offset = 4 + 8 * records.len();
        for (platform, encoding, sub) in records {
            put16(&mut v, *platform);
            put16(&mut v, *encoding);
            put32(&mut v, offset as u32);
            offset += sub.len();
        }
        for (_, _, sub) in records {
            v.extend_from_slice(sub);
        }
        v
    }

    #[test]
    fn format4_maps_by_delta_and_by_glyph_array() {
        let f4 = format4_subtable();
        let table = cmap_table(&[(3, 1, f4.as_slice())]);
        let cmap = Cmap::parse(&table).unwrap();
        assert_eq!(cmap.format(), 4);
        assert_eq!(cmap.glyph_id('A'), Some(5));
        assert_eq!(cmap.glyph_id('B'), None);
        assert_eq!(cmap.glyph_id('C'), None);
        assert_eq!(cmap.glyph_id('\u{0915}'), Some(10));
        assert_eq!(cmap.glyph_id('\u{0939}'), Some(46));
        assert_eq!(cmap.glyph_id('\u{1F600}'), None);
    }

    #[test]
    fn prefers_the_full_unicode_subtable() {
        let f4 = format4_subtable();
        let f12 = format12_subtable();
        let table = cmap_table(&[(3, 1, f4.as_slice()), (3, 10, f12.as_slice())]);
        let cmap = Cmap::parse(&table).unwrap();
        assert_eq!(cmap.format(), 12);
        assert_eq!(cmap.glyph_id('\u{1F601}'), Some(101));
        assert_eq!(cmap.glyph_id('\u{0915}'), Some(10));
        assert_eq!(cmap.glyph_id('A'), None);
    }

    #[test]
    fn rejects_fonts_without_a_unicode_cmap() {
        let f4 = format4_subtable();
        let table = cmap_table(&[(1, 0, f4.as_slice())]);
        assert_eq!(Cmap::parse(&table).unwrap_err(), Error::NoUnicodeCmap);
    }
}
