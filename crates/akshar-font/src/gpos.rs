//! Glyph positioning (`GPOS`): single and pair adjustment, mark to base,
//! mark to ligature and mark to mark. Written from the OpenType
//! specification.

use crate::context::{find_match, Pass};
use crate::layout::{ClassDef, Coverage, Gdef, Glyph, Layout, Lookup, FLAG_IGNORABLE};
use crate::util::{i16_at, u16_at};

#[derive(Debug, Clone, Copy)]
pub struct Gpos<'a> {
    layout: Layout<'a>,
    gdef: Option<Gdef<'a>>,
}

/// The four placement and advance values of a value record, in font units.
#[derive(Debug, Clone, Copy, Default)]
struct Value {
    x: i32,
    y: i32,
    x_adv: i32,
    y_adv: i32,
}

impl Value {
    fn is_zero(&self) -> bool {
        self.x == 0 && self.y == 0 && self.x_adv == 0 && self.y_adv == 0
    }

    fn add_to(&self, g: &mut Glyph) {
        g.x_offset += self.x;
        g.y_offset += self.y;
        g.x_advance += self.x_adv;
        g.y_advance += self.y_adv;
    }
}

fn value_size(format: u16) -> usize {
    (format & 0xFF).count_ones() as usize * 2
}

fn value(d: &[u8], off: usize, format: u16) -> Option<Value> {
    let mut v = Value::default();
    let mut p = off;
    for (bit, slot) in [
        (1, &mut v.x),
        (2, &mut v.y),
        (4, &mut v.x_adv),
        (8, &mut v.y_adv),
    ] {
        if format & bit != 0 {
            *slot = i32::from(i16_at(d, p)?);
            p += 2;
        }
    }
    Some(v)
}

fn anchor(d: &[u8], off: usize) -> Option<(i32, i32)> {
    let a = d.get(off..)?;
    Some((i32::from(i16_at(a, 2)?), i32::from(i16_at(a, 4)?)))
}

impl<'a> Gpos<'a> {
    pub(crate) fn new(layout: Layout<'a>, gdef: Option<Gdef<'a>>) -> Self {
        Gpos { layout, gdef }
    }

    pub fn layout(&self) -> &Layout<'a> {
        &self.layout
    }

    fn is_mark(&self, g: &Glyph) -> bool {
        self.gdef.is_some_and(|d| d.is_mark(g.gid))
    }

    fn skip(&self, lk: &Lookup, g: &Glyph) -> bool {
        g.flags & FLAG_IGNORABLE != 0
            || self
                .gdef
                .is_some_and(|d| d.skips(lk.flag, lk.mark_set, g.gid))
    }

    /// Run one lookup over the buffer. Only glyphs whose mask shares a bit
    /// with `mask` start a match.
    pub fn apply_lookup(&self, index: u16, buf: &mut [Glyph], mask: u32) {
        let Some(lk) = self.layout.lookup(index) else {
            return;
        };
        let mut i = 0;
        while i < buf.len() {
            if buf[i].mask & mask == 0 || self.skip(&lk, &buf[i]) {
                i += 1;
                continue;
            }
            let step = lk
                .subtables
                .iter()
                .find_map(|st| self.apply_sub(&lk, st, buf, i, (mask, 0)));
            i += step.unwrap_or(1).max(1);
        }
    }

    /// `(mask, depth)`: the pass mask and how deeply lookups are nested.
    fn apply_sub(
        &self,
        lk: &Lookup,
        st: &[u8],
        buf: &mut [Glyph],
        i: usize,
        (mask, depth): (u32, u8),
    ) -> Option<usize> {
        match lk.kind {
            7 | 8 => {
                let skip = |g: &Glyph| self.skip(lk, g);
                let pass = Pass {
                    mask,
                    per_syllable: false,
                };
                let m = find_match(st, lk.kind == 8, buf, i, &skip, pass)?;
                if depth < 4 {
                    for &(seq, index) in &m.records {
                        let Some(&p) = m.pos.get(usize::from(seq)) else {
                            continue;
                        };
                        let Some(nested) = self.layout.lookup(index) else {
                            continue;
                        };
                        let _ = nested
                            .subtables
                            .iter()
                            .find_map(|st| self.apply_sub(&nested, st, buf, p, (mask, depth + 1)));
                    }
                }
                Some(m.pos.last().map_or(1, |l| l + 1 - i))
            }
            1 => single(st, buf, i),
            2 => self.pair(lk, st, buf, i),
            4 => self.mark_to_base(st, buf, i, false),
            5 => self.mark_to_base(st, buf, i, true),
            6 => self.mark_to_mark(st, buf, i),
            _ => None,
        }
    }

    fn pair(&self, lk: &Lookup, st: &[u8], buf: &mut [Glyph], i: usize) -> Option<usize> {
        let first = buf[i].gid;
        let ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(first)?;
        let j = (i + 1..buf.len()).find(|&j| !self.skip(lk, &buf[j]))?;
        let second = buf[j].gid;
        let (f1, f2) = (u16_at(st, 4)?, u16_at(st, 6)?);
        let (s1, s2) = (value_size(f1), value_size(f2));
        let (v1, v2) = match u16_at(st, 0)? {
            1 => {
                let set = st.get(u16_at(st, 10 + ci * 2)? as usize..)?;
                let n = u16_at(set, 0)? as usize;
                let rec = 2 + s1 + s2;
                // Each record: second glyph, value1, value2.
                let k = (0..n).find(|&k| u16_at(set, 2 + k * rec) == Some(second))?;
                let at = 2 + k * rec + 2;
                (value(set, at, f1)?, value(set, at + s1, f2)?)
            }
            2 => {
                let cd1 = ClassDef::at(st, u16_at(st, 8)? as usize)?;
                let cd2 = ClassDef::at(st, u16_at(st, 10)? as usize)?;
                let n2 = u16_at(st, 14)? as usize;
                let (c1, c2) = (cd1.class(first) as usize, cd2.class(second) as usize);
                let at = 16 + (c1 * n2 + c2) * (s1 + s2);
                (value(st, at, f1)?, value(st, at + s1, f2)?)
            }
            _ => return None,
        };
        v1.add_to(&mut buf[i]);
        v2.add_to(&mut buf[j]);
        Some(if v2.is_zero() { 1 } else { j - i + 1 })
    }

    /// Mark to base (type 4) or mark to ligature (type 5).
    fn mark_to_base(
        &self,
        st: &[u8],
        buf: &mut [Glyph],
        i: usize,
        ligature: bool,
    ) -> Option<usize> {
        let mark_ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(buf[i].gid)?;
        // The base is the closest earlier glyph that is not a mark.
        let b = (0..i)
            .rev()
            .find(|&b| !self.is_mark(&buf[b]) && buf[b].flags & FLAG_IGNORABLE == 0)?;
        let base_ci = Coverage::at(st, u16_at(st, 4)? as usize)?.index(buf[b].gid)?;
        let classes = u16_at(st, 6)? as usize;
        let marks = st.get(u16_at(st, 8)? as usize..)?;
        let bases = st.get(u16_at(st, 10)? as usize..)?;
        let class = u16_at(marks, 2 + mark_ci * 4)? as usize;
        let mark_anchor = anchor(marks, u16_at(marks, 2 + mark_ci * 4 + 2)? as usize)?;
        let base_anchor = if ligature {
            // LigatureArray: each LigatureAttach has rows of per-class anchors.
            let lig = bases.get(u16_at(bases, 2 + base_ci * 2)? as usize..)?;
            let comps = u16_at(lig, 0)? as usize;
            let comp = comps.checked_sub(1)?; // attach to the last component
            let off = u16_at(lig, 2 + (comp * classes + class) * 2)?;
            anchor(lig, off as usize)?
        } else {
            let off = u16_at(bases, 2 + (base_ci * classes + class) * 2)?;
            anchor(bases, off as usize)?
        };
        attach(buf, i, b, base_anchor, mark_anchor);
        Some(1)
    }

    fn mark_to_mark(&self, st: &[u8], buf: &mut [Glyph], i: usize) -> Option<usize> {
        let mark_ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(buf[i].gid)?;
        let b = i.checked_sub(1)?;
        // The previous glyph must itself be a mark.
        let base_ci = Coverage::at(st, u16_at(st, 4)? as usize)?.index(buf[b].gid)?;
        let classes = u16_at(st, 6)? as usize;
        let marks = st.get(u16_at(st, 8)? as usize..)?;
        let bases = st.get(u16_at(st, 10)? as usize..)?;
        let class = u16_at(marks, 2 + mark_ci * 4)? as usize;
        let mark_anchor = anchor(marks, u16_at(marks, 2 + mark_ci * 4 + 2)? as usize)?;
        let off = u16_at(bases, 2 + (base_ci * classes + class) * 2)?;
        attach(buf, i, b, anchor(bases, off as usize)?, mark_anchor);
        Some(1)
    }

    /// Turn recorded attachments into final offsets. Call once after every
    /// positioning lookup has run (left-to-right text).
    pub fn finish_attachments(buf: &mut [Glyph]) {
        for i in 0..buf.len() {
            resolve(buf, i);
        }
    }
}

fn single(st: &[u8], buf: &mut [Glyph], i: usize) -> Option<usize> {
    let ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(buf[i].gid)?;
    let format = u16_at(st, 4)?;
    let v = match u16_at(st, 0)? {
        1 => value(st, 6, format)?,
        2 => value(st, 8 + ci * value_size(format), format)?,
        _ => return None,
    };
    v.add_to(&mut buf[i]);
    Some(1)
}

fn attach(
    buf: &mut [Glyph],
    mark: usize,
    base: usize,
    base_anchor: (i32, i32),
    mark_anchor: (i32, i32),
) {
    buf[mark].x_offset = base_anchor.0 - mark_anchor.0;
    buf[mark].y_offset = base_anchor.1 - mark_anchor.1;
    buf[mark].attach_back = (mark - base) as u32;
}

/// Add the anchor glyph's own offset (resolving chains first) and undo the
/// pen movement between the anchor glyph and the mark.
fn resolve(buf: &mut [Glyph], i: usize) {
    let back = buf[i].attach_back as usize;
    if back == 0 {
        return;
    }
    buf[i].attach_back = 0;
    let j = i - back;
    resolve(buf, j);
    buf[i].x_offset += buf[j].x_offset;
    buf[i].y_offset += buf[j].y_offset;
    let moved: i32 = buf[j..i].iter().map(|g| g.x_advance).sum();
    buf[i].x_offset -= moved;
}
