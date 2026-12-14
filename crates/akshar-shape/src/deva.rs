//! The Devanagari shaping pass.
//!
//! Written from the public OpenType specification for Devanagari
//! ("Developing OpenType fonts for Devanagari", script tag `dev2`):
//!
//! 1. map characters to glyphs, composing nukta letters the font has;
//! 2. split into syllables and give a broken syllable a dotted circle;
//! 3. find each syllable's base consonant and mark which glyphs each
//!    feature may touch (reph, half forms, below and post-base forms);
//! 4. apply `nukt akhn rphf rkrf pref blwf abvf half pstf vatu cjct`, one
//!    feature at a time;
//! 5. move the reph and the pre-base vowel sign to their final places;
//! 6. apply `pres abvs blws psts haln`, then the general features;
//! 7. set advances from `hmtx` and apply `GPOS`.

use akshar_font::{Glyph, Pass, FLAG_IGNORABLE, FLAG_LIGATED};
use akshar_indic::devanagari::{
    category, matra_position, Category, MatraPosition, DOTTED_CIRCLE, RA,
};
use akshar_indic::syllable::{syllables, Syllable, SyllableKind};

use crate::Shaper;

/// Script tags to try, best first.
pub const SCRIPT_TAGS: [[u8; 4]; 2] = [*b"dev2", *b"deva"];

// Feature masks: which glyphs a feature may touch.
const M_GLOBAL: u32 = 1;
const M_RPHF: u32 = 1 << 1;
const M_PREF: u32 = 1 << 2;
const M_BLWF: u32 = 1 << 3;
const M_ABVF: u32 = 1 << 4;
const M_HALF: u32 = 1 << 5;
const M_PSTF: u32 = 1 << 6;

// Roles recorded on glyphs, kept through ligation by OR-ing.
const F_BASE: u32 = 1;
const F_REPH: u32 = 1 << 1;
const F_PRE_MATRA: u32 = 1 << 2;
/// A mark the reph may be placed after: nukta, virama, vowel signs.
const F_HOP: u32 = 1 << 3;
/// A virama; it counts as visible while no ligature has swallowed it.
const F_HALANT: u32 = 1 << 4;

/// The features applied one at a time before reordering, with the mask of
/// glyphs each may touch.
const BASIC: [(&[u8; 4], u32); 11] = [
    (b"nukt", M_GLOBAL),
    (b"akhn", M_GLOBAL),
    (b"rphf", M_RPHF),
    (b"rkrf", M_GLOBAL),
    (b"pref", M_PREF),
    (b"blwf", M_BLWF),
    (b"abvf", M_ABVF),
    (b"half", M_HALF),
    (b"pstf", M_PSTF),
    (b"vatu", M_GLOBAL),
    (b"cjct", M_GLOBAL),
];

const AFTER_REORDER: [&[u8; 4]; 5] = [b"pres", b"abvs", b"blws", b"psts", b"haln"];
const GENERAL: [&[u8; 4]; 4] = [b"calt", b"clig", b"liga", b"rclt"];
const POSITIONING: [&[u8; 4]; 7] = [
    b"dist", b"abvm", b"blwm", b"kern", b"curs", b"mark", b"mkmk",
];

/// A character on its way to becoming a glyph.
#[derive(Clone, Copy)]
struct Item {
    ch: char,
    cluster: u32,
}

/// Canonical compositions of a consonant and a nukta.
const NUKTA_PAIRS: [(char, char); 11] = [
    ('\u{0915}', '\u{0958}'),
    ('\u{0916}', '\u{0959}'),
    ('\u{0917}', '\u{095A}'),
    ('\u{091C}', '\u{095B}'),
    ('\u{0921}', '\u{095C}'),
    ('\u{0922}', '\u{095D}'),
    ('\u{092B}', '\u{095E}'),
    ('\u{092F}', '\u{095F}'),
    ('\u{0928}', '\u{0929}'),
    ('\u{0930}', '\u{0931}'),
    ('\u{0933}', '\u{0934}'),
];

fn is_mark(c: char) -> bool {
    matches!(
        category(c),
        Category::VowelSign
            | Category::Nukta
            | Category::Virama
            | Category::Bindu
            | Category::Visarga
            | Category::Cantillation
            | Category::Zwj
    )
}

/// Characters with clusters. A mark joins the cluster of the character it
/// follows. A consonant and nukta become one letter when the font has it.
fn to_items(s: &Shaper, text: &str) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut last_base = 0u32;
    for (i, ch) in text.chars().enumerate() {
        let i = i as u32;
        if !is_mark(ch) {
            last_base = i;
        }
        let cluster = last_base;
        if ch == '\u{093C}' {
            if let Some(prev) = items.last_mut() {
                let composed = NUKTA_PAIRS
                    .iter()
                    .find(|(base, _)| *base == prev.ch)
                    .map(|&(_, c)| c)
                    .filter(|&c| s.cmap.glyph_id(c).is_some());
                if let Some(c) = composed {
                    prev.ch = c;
                    continue;
                }
            }
        }
        items.push(Item { ch, cluster });
    }
    items
}

/// Two joins that keep broken text together the way the font expects: a dead
/// RA (RA + virama) followed by a mark with no base joins the broken
/// syllable that follows, because the RA could have been a reph; and a
/// broken syllable ending in a virama takes a following RA.
fn join_ra_virama(chars: &[char], syls: Vec<Syllable>) -> Vec<Syllable> {
    let mut out: Vec<Syllable> = Vec::with_capacity(syls.len());
    for syl in syls {
        if let Some(prev) = out.last_mut() {
            let dead_ra = prev.kind == SyllableKind::Consonant
                && prev.end - prev.start == 2
                && chars[prev.start] == RA;
            // A broken syllable that ends in a virama takes a following RA
            // as its below-base form.
            let ra_after = prev.kind == SyllableKind::Broken
                && category(chars[prev.end - 1]) == Category::Virama
                && syl.kind == SyllableKind::Consonant
                && chars[syl.start] == RA;
            if ra_after {
                prev.end = syl.end;
                continue;
            }
            if dead_ra && syl.kind == SyllableKind::Broken {
                prev.end = syl.end;
                prev.kind = SyllableKind::Broken;
                continue;
            }
        }
        out.push(syl);
    }
    out
}

pub(crate) fn shape(s: &Shaper, text: &str) -> Vec<Glyph> {
    let items = to_items(s, text);
    let chars: Vec<char> = items.iter().map(|i| i.ch).collect();

    // Build glyphs syllable by syllable.
    let mut buf: Vec<Glyph> = Vec::with_capacity(items.len() + 2);
    for (n, syl) in join_ra_virama(&chars, syllables(&chars)).iter().enumerate() {
        let mut part: Vec<Item> = items[syl.start..syl.end].to_vec();
        let mut kind = syl.kind;
        if kind == SyllableKind::Broken {
            part.insert(
                0,
                Item {
                    ch: DOTTED_CIRCLE,
                    cluster: part[0].cluster,
                },
            );
            kind = SyllableKind::Standalone;
        }
        let roles = classify(s, &part, kind);
        for (item, (mut flags, mask)) in part.iter().zip(roles) {
            if matches!(item.ch, '\u{200C}' | '\u{200D}') {
                flags |= FLAG_IGNORABLE;
            }
            buf.push(Glyph {
                gid: s.cmap.glyph_id(item.ch).unwrap_or(0),
                cluster: item.cluster,
                mask,
                syllable: n as u32,
                flags,
                ..Glyph::default()
            });
        }
    }

    for (tag, mask) in BASIC {
        gsub_stage(s, &mut buf, &[tag], mask);
    }
    final_reorder(&mut buf);
    gsub_stage(s, &mut buf, &AFTER_REORDER, M_GLOBAL);
    gsub_stage(s, &mut buf, &GENERAL, M_GLOBAL);

    // Joiners are never drawn: they become the space glyph with no advance.
    let joiners = [s.cmap.glyph_id('\u{200C}'), s.cmap.glyph_id('\u{200D}')];
    let space = s.cmap.glyph_id(' ');
    for g in &mut buf {
        g.x_advance = i32::from(s.hmtx.advance(g.gid));
        if joiners.contains(&Some(g.gid)) {
            if let Some(sp) = space {
                g.gid = sp;
            }
            g.x_advance = 0;
        }
    }
    if let Some(gpos) = &s.gpos {
        let mut lookups: Vec<u16> = POSITIONING
            .iter()
            .flat_map(|f| gpos.layout().feature_lookups(&SCRIPT_TAGS, f))
            .collect();
        lookups.sort_unstable();
        lookups.dedup();
        for index in lookups {
            gpos.apply_lookup(index, &mut buf, u32::MAX);
        }
        akshar_font::Gpos::finish_attachments(&mut buf);
    }
    buf
}

fn gsub_stage(s: &Shaper, buf: &mut Vec<Glyph>, features: &[&[u8; 4]], mask: u32) {
    let Some(gsub) = &s.gsub else { return };
    let mut lookups: Vec<u16> = features
        .iter()
        .flat_map(|f| gsub.layout().feature_lookups(&SCRIPT_TAGS, f))
        .collect();
    lookups.sort_unstable();
    lookups.dedup();
    let pass = Pass {
        mask,
        per_syllable: true,
    };
    for index in lookups {
        gsub.apply_lookup(index, buf, pass);
    }
}

/// Whether the font gives consonant `c`, after a virama, a below-base or
/// post-base shape.
fn has_subjoined_form(s: &Shaper, c: char) -> bool {
    if let Some(&known) = s.form_cache.borrow().get(&c) {
        return known;
    }
    let found = (|| {
        let gsub = s.gsub.as_ref()?;
        let virama = s.cmap.glyph_id('\u{094D}')?;
        let cons = s.cmap.glyph_id(c)?;
        let ka = s.cmap.glyph_id('\u{0915}')?;
        let all = M_GLOBAL | M_PREF | M_BLWF | M_ABVF | M_PSTF;
        for feature in [b"pref", b"blwf", b"pstf"] {
            for index in gsub.layout().feature_lookups(&SCRIPT_TAGS, feature) {
                for seq in [vec![virama, cons], vec![ka, virama, cons]] {
                    let mut buf: Vec<Glyph> = seq
                        .iter()
                        .map(|&gid| Glyph {
                            gid,
                            mask: all,
                            ..Glyph::default()
                        })
                        .collect();
                    let pass = Pass {
                        mask: all,
                        per_syllable: false,
                    };
                    gsub.apply_lookup(index, &mut buf, pass);
                    let now: Vec<u16> = buf.iter().map(|g| g.gid).collect();
                    if now != seq {
                        return Some(true);
                    }
                }
            }
        }
        Some(false)
    })()
    .unwrap_or(false);
    s.form_cache.borrow_mut().insert(c, found);
    found
}

/// Roles and feature masks for each character of one syllable.
fn classify(s: &Shaper, part: &[Item], kind: SyllableKind) -> Vec<(u32, u32)> {
    let cats: Vec<Category> = part.iter().map(|i| category(i.ch)).collect();
    let n = part.len();
    let mut out = vec![(0u32, M_GLOBAL); n];

    let mut reph_end = 0;
    let base = if kind == SyllableKind::Consonant {
        if n >= 3
            && part[0].ch == RA
            && cats[1] == Category::Virama
            && cats[2] == Category::Consonant
        {
            reph_end = 2;
            out[0] = (F_REPH, M_GLOBAL | M_RPHF);
            out[1] = (F_REPH, M_GLOBAL | M_RPHF);
        }
        let consonants: Vec<usize> = (reph_end..n)
            .filter(|&k| cats[k] == Category::Consonant)
            .collect();
        let mut base = consonants.first().copied().unwrap_or(0);
        for &k in consonants.iter().skip(1).rev() {
            // A consonant after a virama that takes a below or post-base
            // form is not the base; look further back.
            let joined = (reph_end..k).rev().find(|&j| cats[j] != Category::Nukta);
            let after_virama = joined.is_some_and(|j| cats[j] == Category::Virama);
            if after_virama && has_subjoined_form(s, part[k].ch) {
                continue;
            }
            base = k;
            break;
        }
        base
    } else {
        0
    };

    // A virama followed by ZWNJ must not join: no half form, no conjunct.
    let mut blocked = vec![false; n];
    for k in 1..n.saturating_sub(1) {
        if cats[k] == Category::Virama && cats[k + 1] == Category::Zwnj {
            blocked[k] = true;
            if let Some(c) = (0..k).rev().find(|&j| cats[j] != Category::Nukta) {
                blocked[c] = true;
            }
        }
    }
    // A virama followed by ZWJ asks for a half form of the consonant.
    for k in 1..n.saturating_sub(1) {
        if cats[k] == Category::Virama && cats[k + 1] == Category::Zwj && !blocked[k] {
            out[k].1 |= M_HALF;
            out[k + 1].1 |= M_HALF;
            if let Some(c) = (0..k).rev().find(|&j| cats[j] != Category::Nukta) {
                out[c].1 |= M_HALF;
            }
        }
    }
    for k in reph_end..n {
        if blocked[k] {
            continue;
        }
        if k < base {
            out[k].1 |= M_HALF | M_BLWF;
        } else if k > base {
            out[k].1 |= M_PREF | M_BLWF | M_ABVF | M_PSTF;
        }
    }
    out[base].0 |= F_BASE;
    for k in reph_end..base {
        if cats[k] == Category::Virama {
            out[k].0 |= F_HALANT;
        }
    }
    for k in base + 1..n {
        let pos = matra_position(part[k].ch);
        out[k].0 |= match (cats[k], pos) {
            (Category::VowelSign, Some(MatraPosition::PreBase)) => F_PRE_MATRA,
            (Category::VowelSign | Category::Nukta, _) => F_HOP,
            (Category::Virama, _) => F_HOP | F_HALANT,
            _ => 0,
        };
    }
    out
}

/// Give every glyph in `a..=b` the smallest cluster among them. As in the
/// usual cluster rules, the range also grows to take in neighbours that
/// share a cluster with its two ends, so a mark stays with its base.
fn merge_clusters(buf: &mut [Glyph], a: usize, b: usize) {
    let (mut lo, mut hi) = (a.min(b), a.max(b));
    let min = buf[lo..=hi].iter().map(|g| g.cluster).min().unwrap_or(0);
    while hi + 1 < buf.len() && buf[hi + 1].cluster == buf[hi].cluster {
        hi += 1;
    }
    while lo > 0 && buf[lo - 1].cluster == buf[lo].cluster {
        lo -= 1;
    }
    for g in &mut buf[lo..=hi] {
        g.cluster = min;
    }
}

/// Move the pre-base vowel sign to the start of its syllable and the reph
/// to just after the base.
fn final_reorder(buf: &mut [Glyph]) {
    let mut a = 0;
    while a < buf.len() {
        let id = buf[a].syllable;
        let mut b = a;
        while b < buf.len() && buf[b].syllable == id {
            b += 1;
        }
        reorder_syllable(&mut buf[a..b]);
        a = b;
    }
}

fn reorder_syllable(syl: &mut [Glyph]) {
    let n = syl.len();
    // Pre-base vowel signs go before the base, after the last virama that
    // is still showing, or to the front when every virama became a half form.
    for k in 0..n {
        if syl[k].flags & F_PRE_MATRA == 0 {
            continue;
        }
        let base = (0..k)
            .rev()
            .find(|&j| syl[j].flags & F_BASE != 0)
            .unwrap_or(0);
        let target = (0..base)
            .rev()
            .find(|&j| syl[j].flags & F_HALANT != 0 && syl[j].flags & FLAG_LIGATED == 0)
            .map_or(0, |j| j + 1);
        if target < k {
            merge_clusters(syl, target, k);
            syl[target..=k].rotate_right(1);
        }
    }
    // The reph, if the font formed one, goes after the base and any vowel
    // signs and marks that follow it. When a virama before the base is
    // still showing (it formed no half form), the reph goes just after it.
    let reph: Vec<usize> = (0..n).filter(|&k| syl[k].flags & F_REPH != 0).collect();
    let base = (0..n).rev().find(|&k| syl[k].flags & F_BASE != 0);
    if let (&[r], Some(base)) = (reph.as_slice(), base) {
        if r < base {
            let visible = (r + 1..base)
                .rev()
                .find(|&j| syl[j].flags & F_HALANT != 0 && syl[j].flags & FLAG_LIGATED == 0);
            let mut t = match visible {
                Some(j) => j + 1,
                None => base + 1,
            };
            while visible.is_none() && t < n && syl[t].flags & F_HOP != 0 {
                t += 1;
            }
            // Positions r+1..t shift left by one; the reph lands at t - 1.
            merge_clusters(syl, r, t - 1);
            syl[r..t].rotate_left(1);
        }
    }
}
