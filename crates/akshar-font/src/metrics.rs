//! `head`, `hhea`, `maxp` and `hmtx`.

use crate::util::{i16_at, u16_at};
use crate::{Error, Font};

/// The fields of `head` that drawing and layout need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    pub units_per_em: u16,
    pub x_min: i16,
    pub y_min: i16,
    pub x_max: i16,
    pub y_max: i16,
    /// `true` when `loca` holds 32-bit offsets.
    pub long_loca: bool,
}

/// The fields of `hhea` that layout needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hhea {
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
    pub number_of_h_metrics: u16,
}

impl<'a> Font<'a> {
    fn required(&self, tag: &[u8; 4]) -> Result<&'a [u8], Error> {
        self.table(tag).ok_or(Error::MissingTable(*tag))
    }

    pub fn head(&self) -> Result<Head, Error> {
        let d = self.required(b"head")?;
        let f = |o| i16_at(d, o).ok_or(Error::UnexpectedEnd);
        Ok(Head {
            units_per_em: u16_at(d, 18).ok_or(Error::UnexpectedEnd)?,
            x_min: f(36)?,
            y_min: f(38)?,
            x_max: f(40)?,
            y_max: f(42)?,
            long_loca: f(50)? != 0,
        })
    }

    pub fn hhea(&self) -> Result<Hhea, Error> {
        let d = self.required(b"hhea")?;
        let f = |o| i16_at(d, o).ok_or(Error::UnexpectedEnd);
        Ok(Hhea {
            ascender: f(4)?,
            descender: f(6)?,
            line_gap: f(8)?,
            number_of_h_metrics: u16_at(d, 34).ok_or(Error::UnexpectedEnd)?,
        })
    }

    /// Number of glyphs, from `maxp`.
    pub fn num_glyphs(&self) -> Result<u16, Error> {
        let d = self.required(b"maxp")?;
        u16_at(d, 4).ok_or(Error::UnexpectedEnd)
    }

    /// Horizontal metrics for every glyph: advance widths from `hmtx`.
    pub fn hmtx(&self) -> Result<Hmtx<'a>, Error> {
        let n = self.hhea()?.number_of_h_metrics;
        Ok(Hmtx {
            data: self.required(b"hmtx")?,
            count: usize::from(n),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Hmtx<'a> {
    data: &'a [u8],
    count: usize,
}

impl Hmtx<'_> {
    /// Advance width in font units. Glyphs past the last long metric share
    /// the last advance, as the specification says.
    pub fn advance(&self, gid: u16) -> u16 {
        if self.count == 0 {
            return 0;
        }
        let i = usize::from(gid).min(self.count - 1);
        u16_at(self.data, i * 4).unwrap_or(0)
    }
}
