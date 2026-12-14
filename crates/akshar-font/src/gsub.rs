//! Glyph substitution (`GSUB`): lookup types 1 to 6 (single, multiple,
//! alternate, ligature, context and chained context). Written from the
//! OpenType specification.

use crate::context::{find_match, u16s, Pass};
use crate::layout::{Coverage, Gdef, Glyph, Layout, Lookup, FLAG_LIGATED};
use crate::util::{i16_at, u16_at};

const MAX_NESTING: u8 = 6;

#[derive(Debug, Clone, Copy)]
struct Ctx {
    pass: Pass,
    depth: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct Gsub<'a> {
    layout: Layout<'a>,
    gdef: Option<Gdef<'a>>,
}

impl<'a> Gsub<'a> {
    pub(crate) fn new(layout: Layout<'a>, gdef: Option<Gdef<'a>>) -> Self {
        Gsub { layout, gdef }
    }

    pub fn layout(&self) -> &Layout<'a> {
        &self.layout
    }

    fn skip(&self, lk: &Lookup, g: &Glyph) -> bool {
        self.gdef
            .is_some_and(|d| d.skips(lk.flag, lk.mark_set, g.gid))
    }

    fn next(&self, lk: &Lookup, buf: &[Glyph], from: usize) -> Option<usize> {
        (from..buf.len()).find(|&j| !self.skip(lk, &buf[j]))
    }

    /// Run one lookup over the whole buffer.
    pub fn apply_lookup(&self, index: u16, buf: &mut Vec<Glyph>, pass: Pass) {
        let Some(lk) = self.layout.lookup(index) else {
            return;
        };
        if !(1..=6).contains(&lk.kind) {
            return;
        }
        let ctx = Ctx { pass, depth: 0 };
        let mut i = 0;
        while i < buf.len() {
            if buf[i].mask & pass.mask == 0 || self.skip(&lk, &buf[i]) {
                i += 1;
                continue;
            }
            i = self
                .apply_at(&lk, buf, i, ctx)
                .map_or(i + 1, |n| n.max(i + 1));
        }
    }

    /// Try each subtable at `i`; the index to continue from if one applied.
    fn apply_at(&self, lk: &Lookup, buf: &mut Vec<Glyph>, i: usize, ctx: Ctx) -> Option<usize> {
        lk.subtables
            .iter()
            .find_map(|st| self.apply_sub(lk, st, buf, i, ctx))
    }

    fn apply_sub(
        &self,
        lk: &Lookup,
        st: &[u8],
        buf: &mut Vec<Glyph>,
        i: usize,
        ctx: Ctx,
    ) -> Option<usize> {
        match lk.kind {
            1 => single(st, buf, i),
            2 => multiple(st, buf, i),
            3 => alternate(st, buf, i),
            4 => self.ligature(lk, st, buf, i, ctx),
            5 | 6 => self.context(lk, st, buf, i, ctx),
            _ => None,
        }
    }

    fn same_syllable(ctx: Ctx, buf: &[Glyph], a: usize, b: usize) -> bool {
        !ctx.pass.per_syllable || buf[a].syllable == buf[b].syllable
    }

    fn ligature(
        &self,
        lk: &Lookup,
        st: &[u8],
        buf: &mut Vec<Glyph>,
        i: usize,
        ctx: Ctx,
    ) -> Option<usize> {
        let cov = Coverage::at(st, u16_at(st, 2)? as usize)?;
        let ci = cov.index(buf[i].gid)?;
        let set = st.get(u16_at(st, 6 + ci * 2)? as usize..)?;
        for k in 0..u16_at(set, 0)? as usize {
            let Some(lig) = set.get(u16_at(set, 2 + k * 2)? as usize..) else {
                continue;
            };
            let (Some(lig_gid), Some(ncomp)) = (u16_at(lig, 0), u16_at(lig, 2)) else {
                continue;
            };
            let mut pos = vec![i];
            let mut ok = ncomp >= 1;
            for c in 1..usize::from(ncomp) {
                let j = (|| {
                    let j = self.next(lk, buf, pos.last()? + 1)?;
                    let want = u16_at(lig, 4 + (c - 1) * 2)?;
                    (buf[j].gid == want
                        && buf[j].mask & ctx.pass.mask != 0
                        && Self::same_syllable(ctx, buf, i, j))
                    .then_some(j)
                })();
                match j {
                    Some(j) => pos.push(j),
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                continue;
            }
            let cluster = pos.iter().map(|&p| buf[p].cluster).min().unwrap_or(0);
            let flags = pos.iter().fold(0, |f, &p| f | buf[p].flags);
            let last_cluster = buf[*pos.last()?].cluster;
            for &p in pos[1..].iter().rev() {
                buf.remove(p);
            }
            buf[i].gid = lig_gid;
            buf[i].cluster = cluster;
            buf[i].flags = flags | FLAG_LIGATED;
            // Marks that followed the last component now belong to the
            // ligature, so they share its cluster.
            for g in buf[i + 1..].iter_mut() {
                if g.cluster != last_cluster {
                    break;
                }
                g.cluster = cluster;
            }
            return Some(i + 1);
        }
        None
    }

    fn context(
        &self,
        lk: &Lookup,
        st: &[u8],
        buf: &mut Vec<Glyph>,
        i: usize,
        ctx: Ctx,
    ) -> Option<usize> {
        let skip = |g: &Glyph| self.skip(lk, g);
        let m = find_match(st, lk.kind == 6, buf, i, &skip, ctx.pass)?;
        Some(self.apply_records(buf, m.pos, &m.records, ctx))
    }

    fn apply_records(
        &self,
        buf: &mut Vec<Glyph>,
        mut pos: Vec<usize>,
        recs: &[(u16, u16)],
        ctx: Ctx,
    ) -> usize {
        for &(seq, lookup) in recs {
            let Some(&p) = pos.get(usize::from(seq)) else {
                continue;
            };
            if ctx.depth >= MAX_NESTING || p >= buf.len() {
                continue;
            }
            let Some(nested) = self.layout.lookup(lookup) else {
                continue;
            };
            if self.skip(&nested, &buf[p]) {
                continue;
            }
            let before = buf.len() as isize;
            let inner = Ctx {
                depth: ctx.depth + 1,
                ..ctx
            };
            if self.apply_at(&nested, buf, p, inner).is_none() {
                continue;
            }
            let delta = buf.len() as isize - before;
            if delta != 0 {
                for q in pos.iter_mut().skip(usize::from(seq) + 1) {
                    *q = (*q as isize + delta).max(p as isize + 1) as usize;
                }
            }
        }
        let last = pos.last().copied().unwrap_or(0);
        (last + 1).min(buf.len())
    }
}

fn single(st: &[u8], buf: &mut [Glyph], i: usize) -> Option<usize> {
    let gid = buf[i].gid;
    let ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(gid)?;
    buf[i].gid = match u16_at(st, 0)? {
        1 => (i32::from(gid) + i32::from(i16_at(st, 4)?)) as u16,
        2 => u16_at(st, 6 + ci * 2)?,
        _ => return None,
    };
    Some(i + 1)
}

fn multiple(st: &[u8], buf: &mut Vec<Glyph>, i: usize) -> Option<usize> {
    let ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(buf[i].gid)?;
    let seq = st.get(u16_at(st, 6 + ci * 2)? as usize..)?;
    let n = u16_at(seq, 0)? as usize;
    let gids = u16s(seq, 2, n)?;
    let template = buf[i].clone();
    buf.splice(
        i..=i,
        gids.iter().map(|&g| Glyph {
            gid: g,
            ..template.clone()
        }),
    );
    Some(i + n)
}

fn alternate(st: &[u8], buf: &mut [Glyph], i: usize) -> Option<usize> {
    let ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(buf[i].gid)?;
    let set = st.get(u16_at(st, 6 + ci * 2)? as usize..)?;
    if u16_at(set, 0)? == 0 {
        return None;
    }
    buf[i].gid = u16_at(set, 2)?;
    Some(i + 1)
}
