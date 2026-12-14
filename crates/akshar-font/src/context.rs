//! Context and chained-context matching, shared by `GSUB` (types 5 and 6)
//! and `GPOS` (types 7 and 8). It finds which glyphs a rule matches and
//! which nested lookups to run; each table runs those itself.

use crate::layout::{ClassDef, Coverage, Glyph};
use crate::util::u16_at;

/// Which glyphs a pass may touch, and how matching is limited.
#[derive(Debug, Clone, Copy)]
pub struct Pass {
    /// Only glyphs whose mask shares a bit with this are matched as input.
    pub mask: u32,
    /// Never match across a syllable boundary.
    pub per_syllable: bool,
}

/// A rule that matched: input glyph positions and the nested lookups
/// (sequence index, lookup index) to apply.
pub(crate) struct Matched {
    pub pos: Vec<usize>,
    pub records: Vec<(u16, u16)>,
}

enum Mode<'a> {
    Glyph,
    Class {
        back: Option<ClassDef<'a>>,
        input: ClassDef<'a>,
        ahead: Option<ClassDef<'a>>,
    },
    /// Format 3: each item is an offset to a coverage table.
    Coverage(&'a [u8]),
}

struct Rule {
    back: Vec<u16>,
    input: Vec<u16>,
    ahead: Vec<u16>,
    records: Vec<(u16, u16)>,
}

pub(crate) fn u16s(d: &[u8], off: usize, n: usize) -> Option<Vec<u16>> {
    (0..n).map(|i| u16_at(d, off + i * 2)).collect()
}

fn records(d: &[u8], off: usize, n: usize) -> Option<Vec<(u16, u16)>> {
    (0..n)
        .map(|i| Some((u16_at(d, off + i * 4)?, u16_at(d, off + i * 4 + 2)?)))
        .collect()
}

/// One rule. `with_first` is true for format 3, whose input list includes
/// the first glyph; formats 1 and 2 leave it out.
fn parse_rule(chain: bool, d: &[u8], with_first: bool) -> Option<Rule> {
    let extra = usize::from(!with_first);
    if chain {
        let nb = u16_at(d, 0)? as usize;
        let back = u16s(d, 2, nb)?;
        let mut p = 2 + nb * 2;
        let ni = (u16_at(d, p)? as usize).checked_sub(extra)?;
        let input = u16s(d, p + 2, ni)?;
        p += 2 + ni * 2;
        let na = u16_at(d, p)? as usize;
        let ahead = u16s(d, p + 2, na)?;
        p += 2 + na * 2;
        let ns = u16_at(d, p)? as usize;
        Some(Rule {
            back,
            input,
            ahead,
            records: records(d, p + 2, ns)?,
        })
    } else {
        let ni = (u16_at(d, 0)? as usize).checked_sub(extra)?;
        let ns = u16_at(d, 2)? as usize;
        Some(Rule {
            back: Vec::new(),
            input: u16s(d, 4, ni)?,
            ahead: Vec::new(),
            records: records(d, 4 + ni * 2, ns)?,
        })
    }
}

fn rule_set(set: &[u8], chain: bool) -> Vec<Rule> {
    let n = u16_at(set, 0).unwrap_or(0) as usize;
    (0..n)
        .filter_map(|k| {
            let off = u16_at(set, 2 + k * 2)? as usize;
            parse_rule(chain, set.get(off..)?, false)
        })
        .collect()
}

/// Find the first rule of the subtable `st` that matches at `buf[i]`.
/// `skip` says which glyphs the lookup ignores.
pub(crate) fn find_match(
    st: &[u8],
    chain: bool,
    buf: &[Glyph],
    i: usize,
    skip: &dyn Fn(&Glyph) -> bool,
    pass: Pass,
) -> Option<Matched> {
    let gid = buf[i].gid;
    let (rules, mode, with_first): (Vec<Rule>, Mode, bool) = match u16_at(st, 0)? {
        1 => {
            let ci = Coverage::at(st, u16_at(st, 2)? as usize)?.index(gid)?;
            let set = st.get(u16_at(st, 6 + ci * 2)? as usize..)?;
            (rule_set(set, chain), Mode::Glyph, false)
        }
        2 => {
            Coverage::at(st, u16_at(st, 2)? as usize)?.index(gid)?;
            let cd = |o: usize| ClassDef::at(st, u16_at(st, o)? as usize);
            let (mode, sets_at) = if chain {
                let mode = Mode::Class {
                    back: cd(4),
                    input: cd(6)?,
                    ahead: cd(8),
                };
                (mode, 10)
            } else {
                let mode = Mode::Class {
                    back: None,
                    input: cd(4)?,
                    ahead: None,
                };
                (mode, 6)
            };
            let Mode::Class { input, .. } = &mode else {
                return None;
            };
            let off = u16_at(st, sets_at + 2 + usize::from(input.class(gid)) * 2)? as usize;
            if off == 0 {
                return None;
            }
            (rule_set(st.get(off..)?, chain), mode, false)
        }
        // Format 3 has a two-byte format field, then the layout of a rule.
        3 => (
            vec![parse_rule(chain, st.get(2..)?, true)?],
            Mode::Coverage(st),
            true,
        ),
        _ => return None,
    };
    rules.into_iter().find_map(|rule| {
        let pos = match_rule(buf, i, &mode, &rule, with_first, skip, pass)?;
        Some(Matched {
            pos,
            records: rule.records,
        })
    })
}

fn match_rule(
    buf: &[Glyph],
    i: usize,
    mode: &Mode,
    rule: &Rule,
    with_first: bool,
    skip: &dyn Fn(&Glyph) -> bool,
    pass: Pass,
) -> Option<Vec<usize>> {
    let test = |which: usize, value: u16, gid: u16| -> bool {
        match mode {
            Mode::Glyph => gid == value,
            Mode::Class { back, input, ahead } => {
                let cd = match which {
                    0 => *back,
                    1 => Some(*input),
                    _ => *ahead,
                };
                match cd {
                    Some(c) => c.class(gid) == value,
                    None => value == 0,
                }
            }
            Mode::Coverage(st) => {
                Coverage::at(st, usize::from(value)).is_some_and(|c| c.contains(gid))
            }
        }
    };
    let next = |from: usize| (from..buf.len()).find(|&j| !skip(&buf[j]));
    let prev = |before: usize| (0..before).rev().find(|&j| !skip(&buf[j]));
    let same = |j: usize| !pass.per_syllable || buf[j].syllable == buf[i].syllable;

    let mut items = rule.input.iter();
    if with_first && !test(1, *items.next()?, buf[i].gid) {
        return None;
    }
    let mut pos = vec![i];
    for &item in items {
        let j = next(pos.last()? + 1)?;
        if buf[j].mask & pass.mask == 0 || !same(j) || !test(1, item, buf[j].gid) {
            return None;
        }
        pos.push(j);
    }
    let mut k = pos.last()? + 1;
    for &item in &rule.ahead {
        let j = next(k)?;
        if !same(j) || !test(2, item, buf[j].gid) {
            return None;
        }
        k = j + 1;
    }
    let mut k = i;
    for &item in &rule.back {
        let j = prev(k)?;
        if !same(j) || !test(0, item, buf[j].gid) {
            return None;
        }
        k = j;
    }
    Some(pos)
}
