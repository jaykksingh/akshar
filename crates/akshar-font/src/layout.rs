//! Structures shared by `GSUB` and `GPOS`: script and feature lists, lookups,
//! coverage tables, class definitions, and `GDEF`.

use crate::util::{u16_at, u32_at};
use crate::{Error, Tag};

/// Set in `Glyph::flags` on a glyph made by a ligature substitution.
pub const FLAG_LIGATED: u32 = 1 << 31;

/// Set in `Glyph::flags` on a glyph that positioning lookups must skip, such
/// as a joiner.
pub const FLAG_IGNORABLE: u32 = 1 << 30;

/// One glyph in a shaping buffer, with its position once `GPOS` has run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Glyph {
    pub gid: u16,
    /// Index of the first input character this glyph came from.
    pub cluster: u32,
    /// Bit set of features that may apply to this glyph.
    pub mask: u32,
    /// Syllable number; lookups that work per syllable never match across it.
    pub syllable: u32,
    /// Free bits for the shaper (roles such as reph or pre-base vowel sign).
    pub flags: u32,
    pub x_offset: i32,
    pub y_offset: i32,
    pub x_advance: i32,
    pub y_advance: i32,
    /// For an attached mark: how many glyphs back its anchor glyph is.
    pub attach_back: u32,
}

/// A lookup, with extension subtables resolved.
#[derive(Debug, Clone)]
pub struct Lookup<'a> {
    pub kind: u16,
    pub flag: u16,
    pub mark_set: Option<u16>,
    /// Each slice starts at a subtable's own first byte.
    pub subtables: Vec<&'a [u8]>,
}

/// The shared header and lists of a `GSUB` or `GPOS` table.
#[derive(Debug, Clone, Copy)]
pub struct Layout<'a> {
    data: &'a [u8],
    script_list: usize,
    feature_list: usize,
    lookup_list: usize,
    extension_kind: u16,
}

impl<'a> Layout<'a> {
    pub(crate) fn parse(data: &'a [u8], tag: Tag, extension_kind: u16) -> Result<Self, Error> {
        let bad = Error::TableOutOfBounds(tag);
        let off = |o| u16_at(data, o).map(usize::from).ok_or(bad.clone());
        Ok(Layout {
            data,
            script_list: off(4)?,
            feature_list: off(6)?,
            lookup_list: off(8)?,
            extension_kind,
        })
    }

    /// Feature indices for the first of `scripts` the font has, using its
    /// default language system. Falls back to `DFLT`.
    fn feature_indices(&self, scripts: &[Tag]) -> Vec<u16> {
        let d = self.data;
        let base = self.script_list;
        let count = u16_at(d, base).unwrap_or(0) as usize;
        let find = |want: &Tag| -> Option<usize> {
            (0..count).find_map(|i| {
                let rec = base + 2 + i * 6;
                (crate::util::tag_at(d, rec)? == *want)
                    .then(|| base + u16_at(d, rec + 4).map(usize::from).unwrap_or(0))
            })
        };
        let script = scripts
            .iter()
            .chain([b"DFLT"].iter().copied())
            .find_map(find);
        let Some(script) = script else {
            return Vec::new();
        };
        let default = u16_at(d, script).unwrap_or(0) as usize;
        if default == 0 {
            return Vec::new();
        }
        let ls = script + default;
        let n = u16_at(d, ls + 4).unwrap_or(0) as usize;
        let mut out: Vec<u16> = (0..n).filter_map(|i| u16_at(d, ls + 6 + i * 2)).collect();
        if let Some(req) = u16_at(d, ls + 2) {
            if req != 0xFFFF {
                out.push(req);
            }
        }
        out
    }

    /// Lookup indices (sorted, without repeats) that `feature` selects for
    /// the first of `scripts` that the font has.
    pub fn feature_lookups(&self, scripts: &[Tag], feature: &Tag) -> Vec<u16> {
        let d = self.data;
        let base = self.feature_list;
        let total = u16_at(d, base).unwrap_or(0) as usize;
        let mut out = Vec::new();
        for fi in self.feature_indices(scripts) {
            let fi = usize::from(fi);
            if fi >= total {
                continue;
            }
            let rec = base + 2 + fi * 6;
            if crate::util::tag_at(d, rec) != Some(*feature) {
                continue;
            }
            let Some(off) = u16_at(d, rec + 4) else {
                continue;
            };
            let ft = base + usize::from(off);
            let n = u16_at(d, ft + 2).unwrap_or(0) as usize;
            out.extend((0..n).filter_map(|i| u16_at(d, ft + 4 + i * 2)));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every feature tag in the font's feature list (for `font-info`).
    pub fn feature_tags(&self) -> Vec<Tag> {
        let d = self.data;
        let base = self.feature_list;
        let n = u16_at(d, base).unwrap_or(0) as usize;
        let mut v: Vec<Tag> = (0..n)
            .filter_map(|i| crate::util::tag_at(d, base + 2 + i * 6))
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn lookup_count(&self) -> usize {
        u16_at(self.data, self.lookup_list).unwrap_or(0) as usize
    }

    pub fn lookup(&self, index: u16) -> Option<Lookup<'a>> {
        let d = self.data;
        let list = self.lookup_list;
        if usize::from(index) >= self.lookup_count() {
            return None;
        }
        let lt = list + usize::from(u16_at(d, list + 2 + usize::from(index) * 2)?);
        let kind = u16_at(d, lt)?;
        let flag = u16_at(d, lt + 2)?;
        let n = u16_at(d, lt + 4)? as usize;
        let mark_set = (flag & 0x10 != 0)
            .then(|| u16_at(d, lt + 6 + n * 2))
            .flatten();
        let mut subtables = Vec::with_capacity(n);
        let mut real_kind = kind;
        for i in 0..n {
            let so = lt + usize::from(u16_at(d, lt + 6 + i * 2)?);
            if kind == self.extension_kind {
                // format, extensionLookupType, 32-bit offset from here.
                real_kind = u16_at(d, so + 2)?;
                let target = so.checked_add(u32_at(d, so + 4)? as usize)?;
                subtables.push(d.get(target..)?);
            } else {
                subtables.push(d.get(so..)?);
            }
        }
        Some(Lookup {
            kind: real_kind,
            flag,
            mark_set,
            subtables,
        })
    }
}

/// Which glyphs a table applies to, and each one's index in the list.
#[derive(Debug, Clone, Copy)]
pub struct Coverage<'a>(&'a [u8]);

impl<'a> Coverage<'a> {
    /// A coverage table starting at `offset` in `data`.
    pub fn at(data: &'a [u8], offset: usize) -> Option<Self> {
        data.get(offset..).map(Coverage)
    }

    pub fn index(&self, gid: u16) -> Option<usize> {
        let d = self.0;
        let n = u16_at(d, 2)? as usize;
        let (mut lo, mut hi) = (0usize, n);
        match u16_at(d, 0)? {
            1 => {
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let g = u16_at(d, 4 + mid * 2)?;
                    match g.cmp(&gid) {
                        std::cmp::Ordering::Equal => return Some(mid),
                        std::cmp::Ordering::Less => lo = mid + 1,
                        std::cmp::Ordering::Greater => hi = mid,
                    }
                }
                None
            }
            2 => {
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let r = 4 + mid * 6;
                    let (start, end) = (u16_at(d, r)?, u16_at(d, r + 2)?);
                    if gid < start {
                        hi = mid;
                    } else if gid > end {
                        lo = mid + 1;
                    } else {
                        return Some(usize::from(u16_at(d, r + 4)?) + usize::from(gid - start));
                    }
                }
                None
            }
            _ => None,
        }
    }

    pub fn contains(&self, gid: u16) -> bool {
        self.index(gid).is_some()
    }
}

/// Glyph classes; glyphs not listed are class 0.
#[derive(Debug, Clone, Copy)]
pub struct ClassDef<'a>(&'a [u8]);

impl<'a> ClassDef<'a> {
    pub fn at(data: &'a [u8], offset: usize) -> Option<Self> {
        data.get(offset..).map(ClassDef)
    }

    pub fn class(&self, gid: u16) -> u16 {
        let d = self.0;
        let r = || -> Option<u16> {
            match u16_at(d, 0)? {
                1 => {
                    let start = u16_at(d, 2)?;
                    let n = u16_at(d, 4)?;
                    let i = gid.checked_sub(start)?;
                    if i < n {
                        u16_at(d, 6 + usize::from(i) * 2)
                    } else {
                        None
                    }
                }
                2 => {
                    let n = u16_at(d, 2)? as usize;
                    let (mut lo, mut hi) = (0, n);
                    while lo < hi {
                        let mid = (lo + hi) / 2;
                        let rec = 4 + mid * 6;
                        let (s, e) = (u16_at(d, rec)?, u16_at(d, rec + 2)?);
                        if gid < s {
                            hi = mid;
                        } else if gid > e {
                            lo = mid + 1;
                        } else {
                            return u16_at(d, rec + 4);
                        }
                    }
                    None
                }
                _ => None,
            }
        };
        r().unwrap_or(0)
    }
}

/// Glyph classes from `GDEF`: 1 base, 2 ligature, 3 mark, 4 component.
#[derive(Debug, Clone, Copy)]
pub struct Gdef<'a> {
    data: &'a [u8],
    glyph_classes: Option<ClassDef<'a>>,
    mark_attach: Option<ClassDef<'a>>,
    mark_sets: usize,
}

impl<'a> Gdef<'a> {
    pub(crate) fn parse(data: &'a [u8]) -> Option<Self> {
        let off = |o| match u16_at(data, o) {
            Some(0) | None => None,
            Some(v) => Some(usize::from(v)),
        };
        let minor = u16_at(data, 2)?;
        Some(Gdef {
            data,
            glyph_classes: off(4).and_then(|o| ClassDef::at(data, o)),
            mark_attach: off(10).and_then(|o| ClassDef::at(data, o)),
            mark_sets: if minor >= 2 { off(12).unwrap_or(0) } else { 0 },
        })
    }

    pub fn glyph_class(&self, gid: u16) -> u16 {
        self.glyph_classes.map_or(0, |c| c.class(gid))
    }

    pub fn is_mark(&self, gid: u16) -> bool {
        self.glyph_class(gid) == 3
    }

    pub fn mark_attach_class(&self, gid: u16) -> u16 {
        self.mark_attach.map_or(0, |c| c.class(gid))
    }

    pub fn in_mark_set(&self, set: u16, gid: u16) -> bool {
        if self.mark_sets == 0 {
            return false;
        }
        let d = self.data;
        let Some(count) = u16_at(d, self.mark_sets + 2) else {
            return false;
        };
        if set >= count {
            return false;
        }
        let Some(off) = u32_at(d, self.mark_sets + 4 + usize::from(set) * 4) else {
            return false;
        };
        Coverage::at(d, self.mark_sets + off as usize).is_some_and(|c| c.contains(gid))
    }

    /// Whether a lookup with `flag` and `mark_set` ignores this glyph.
    pub fn skips(&self, flag: u16, mark_set: Option<u16>, gid: u16) -> bool {
        match self.glyph_class(gid) {
            1 => flag & 2 != 0,
            2 => flag & 4 != 0,
            3 => {
                if flag & 8 != 0 {
                    return true;
                }
                let ty = flag >> 8;
                if ty != 0 && self.mark_attach_class(gid) != ty {
                    return true;
                }
                flag & 0x10 != 0 && mark_set.is_some_and(|s| !self.in_mark_set(s, gid))
            }
            _ => false,
        }
    }
}
