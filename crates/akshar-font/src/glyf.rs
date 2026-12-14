//! TrueType outlines from `glyf` and `loca`.

use crate::util::{i16_at, u16_at, u32_at};
use crate::{Error, Font};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    /// `false` for a quadratic Bezier control point.
    pub on_curve: bool,
}

/// A glyph outline: closed contours of quadratic points, in font units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    pub contours: Vec<Vec<Point>>,
}

const MAX_DEPTH: u8 = 6;

impl<'a> Font<'a> {
    /// The outline of a glyph. Empty glyphs (spaces) give no contours.
    pub fn outline(&self, gid: u16) -> Result<Outline, Error> {
        let mut out = Outline::default();
        let loca = self.table(b"loca").ok_or(Error::MissingTable(*b"loca"))?;
        let glyf = self.table(b"glyf").ok_or(Error::MissingTable(*b"glyf"))?;
        let long = self.head()?.long_loca;
        collect(
            loca,
            glyf,
            long,
            gid,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            0,
            &mut out,
        );
        Ok(out)
    }
}

fn glyph_data<'a>(loca: &[u8], glyf: &'a [u8], long: bool, gid: u16) -> Option<&'a [u8]> {
    let i = usize::from(gid);
    let (a, b) = if long {
        (u32_at(loca, i * 4)?, u32_at(loca, i * 4 + 4)?)
    } else {
        (
            u32::from(u16_at(loca, i * 2)?) * 2,
            u32::from(u16_at(loca, i * 2 + 2)?) * 2,
        )
    };
    if b <= a {
        return None;
    }
    glyf.get(a as usize..b as usize)
}

/// `m` is [a, b, c, d, e, f]: x' = a*x + c*y + e, y' = b*x + d*y + f.
fn collect(
    loca: &[u8],
    glyf: &[u8],
    long: bool,
    gid: u16,
    m: [f32; 6],
    depth: u8,
    out: &mut Outline,
) {
    let Some(d) = glyph_data(loca, glyf, long, gid) else {
        return;
    };
    let Some(n) = i16_at(d, 0) else { return };
    if n >= 0 {
        simple(d, n as usize, m, out);
    } else if depth < MAX_DEPTH {
        composite(loca, glyf, long, d, m, depth, out);
    }
}

fn simple(d: &[u8], contours: usize, m: [f32; 6], out: &mut Outline) {
    let mut ends = Vec::with_capacity(contours);
    for i in 0..contours {
        match u16_at(d, 10 + i * 2) {
            Some(e) => ends.push(usize::from(e)),
            None => return,
        }
    }
    let Some(&last) = ends.last() else { return };
    let npts = last + 1;
    let Some(ilen) = u16_at(d, 10 + contours * 2) else {
        return;
    };
    let mut p = 12 + contours * 2 + usize::from(ilen);
    let mut flags = Vec::with_capacity(npts);
    while flags.len() < npts {
        let Some(&f) = d.get(p) else { return };
        p += 1;
        flags.push(f);
        if f & 8 != 0 {
            let Some(&r) = d.get(p) else { return };
            p += 1;
            for _ in 0..r {
                if flags.len() < npts {
                    flags.push(f);
                }
            }
        }
    }
    let read = |short: u8, same: u8, p: &mut usize| -> Option<Vec<i32>> {
        let mut v = Vec::with_capacity(npts);
        let mut cur = 0i32;
        for &f in &flags {
            if f & short != 0 {
                let b = i32::from(*d.get(*p)?);
                *p += 1;
                cur += if f & same != 0 { b } else { -b };
            } else if f & same == 0 {
                cur += i32::from(i16_at(d, *p)?);
                *p += 2;
            }
            v.push(cur);
        }
        Some(v)
    };
    let Some(xs) = read(2, 16, &mut p) else {
        return;
    };
    let Some(ys) = read(4, 32, &mut p) else {
        return;
    };
    let mut start = 0;
    for e in ends {
        if e < start || e >= npts {
            return;
        }
        let pts = (start..=e)
            .map(|i| {
                let (x, y) = (xs[i] as f32, ys[i] as f32);
                Point {
                    x: m[0] * x + m[2] * y + m[4],
                    y: m[1] * x + m[3] * y + m[5],
                    on_curve: flags[i] & 1 != 0,
                }
            })
            .collect();
        out.contours.push(pts);
        start = e + 1;
    }
}

fn composite(
    loca: &[u8],
    glyf: &[u8],
    long: bool,
    d: &[u8],
    m: [f32; 6],
    depth: u8,
    out: &mut Outline,
) {
    let mut p = 10;
    loop {
        let (Some(flags), Some(gid)) = (u16_at(d, p), u16_at(d, p + 2)) else {
            return;
        };
        p += 4;
        let (dx, dy);
        if flags & 1 != 0 {
            let (Some(a), Some(b)) = (i16_at(d, p), i16_at(d, p + 2)) else {
                return;
            };
            (dx, dy) = (f32::from(a), f32::from(b));
            p += 4;
        } else {
            let (Some(&a), Some(&b)) = (d.get(p), d.get(p + 1)) else {
                return;
            };
            (dx, dy) = (f32::from(a as i8), f32::from(b as i8));
            p += 2;
        }
        // Point-matching placement (flag bit 1 clear) is not supported; the
        // offsets are then treated as zero.
        let (dx, dy) = if flags & 2 != 0 { (dx, dy) } else { (0.0, 0.0) };
        let f2 = |o: usize| i16_at(d, o).map(|v| f32::from(v) / 16384.0);
        let (mut a, mut b, mut c, mut dd) = (1.0, 0.0, 0.0, 1.0);
        if flags & 8 != 0 {
            let Some(s) = f2(p) else { return };
            (a, dd) = (s, s);
            p += 2;
        } else if flags & 0x40 != 0 {
            let (Some(sx), Some(sy)) = (f2(p), f2(p + 2)) else {
                return;
            };
            (a, dd) = (sx, sy);
            p += 4;
        } else if flags & 0x80 != 0 {
            let (Some(s00), Some(s01), Some(s10), Some(s11)) =
                (f2(p), f2(p + 2), f2(p + 4), f2(p + 6))
            else {
                return;
            };
            (a, b, c, dd) = (s00, s01, s10, s11);
            p += 8;
        }
        // child' = [a b; c d] * point + (dx, dy), then the parent matrix.
        let child = [a, b, c, dd, dx, dy];
        let n = [
            m[0] * child[0] + m[2] * child[1],
            m[1] * child[0] + m[3] * child[1],
            m[0] * child[2] + m[2] * child[3],
            m[1] * child[2] + m[3] * child[3],
            m[0] * child[4] + m[2] * child[5] + m[4],
            m[1] * child[4] + m[3] * child[5] + m[5],
        ];
        collect(loca, glyf, long, gid, n, depth + 1, out);
        if flags & 0x20 == 0 {
            return;
        }
    }
}
