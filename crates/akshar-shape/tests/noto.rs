//! Shaping checks against a real font. They need Noto Sans Devanagari
//! (SIL OFL 1.1), which is never committed: set `AKSHAR_TEST_FONT` to a copy,
//! or put it at `third_party/fonts/NotoSansDevanagari-Regular.ttf`. Without
//! it every test here prints a message and passes.
//!
//! The checks avoid exact glyph numbers, so they hold for any release of the
//! font; exact numbers are compared against HarfBuzz by `tools/check`.

use akshar_font::{Font, Glyph};
use akshar_shape::{format_glyphs, svg, Shaper};

fn load() -> Option<Vec<u8>> {
    let path = std::env::var("AKSHAR_TEST_FONT").unwrap_or_else(|_| {
        format!(
            "{}/../../third_party/fonts/NotoSansDevanagari-Regular.ttf",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    match std::fs::read(&path) {
        Ok(d) => Some(d),
        Err(_) => {
            eprintln!("skipped: no test font at {path} (see docs/THIRD_PARTY.md)");
            None
        }
    }
}

macro_rules! with_shaper {
    ($shaper:ident, $font:ident, $body:block) => {
        let Some(data) = load() else { return };
        let $font = Font::parse(&data).unwrap();
        let $shaper = Shaper::new($font.clone()).unwrap();
        $body
    };
}

fn gid(font: &Font, c: char) -> u16 {
    font.cmap().unwrap().glyph_id(c).unwrap()
}

fn clusters(g: &[Glyph]) -> Vec<u32> {
    g.iter().map(|g| g.cluster).collect()
}

#[test]
fn plain_letters_map_one_to_one() {
    with_shaper!(shaper, font, {
        let g = shaper.shape("नम");
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].gid, gid(&font, 'न'));
        assert_eq!(g[1].gid, gid(&font, 'म'));
        assert_eq!(clusters(&g), vec![0, 1]);
        assert!(g.iter().all(|g| g.x_advance > 0));
    });
}

#[test]
fn the_i_sign_is_drawn_before_its_consonant() {
    with_shaper!(shaper, font, {
        let g = shaper.shape("कि");
        assert_eq!(g.len(), 2);
        assert_eq!(g[1].gid, gid(&font, 'क'));
        assert_ne!(g[0].gid, gid(&font, 'ि'), "the font picks a sized form");
        assert_eq!(clusters(&g), vec![0, 0]);
    });
}

#[test]
fn a_conjunct_becomes_one_glyph() {
    with_shaper!(shaper, font, {
        let g = shaper.shape("क्ष");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].cluster, 0);
        assert_ne!(g[0].gid, gid(&font, 'क'));
    });
}

#[test]
fn reph_moves_after_the_base_consonant() {
    with_shaper!(shaper, font, {
        let g = shaper.shape("र्म");
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].gid, gid(&font, 'म'), "MA first, reph after it");
        assert_eq!(g[1].x_advance, 0, "the reph is a mark with no advance");
        assert_eq!(clusters(&g), vec![0, 0]);
    });
}

#[test]
fn a_vowel_sign_with_no_base_gets_a_dotted_circle() {
    with_shaper!(shaper, font, {
        let g = shaper.shape("ाक");
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].gid, gid(&font, '\u{25CC}'));
        assert_eq!(clusters(&g), vec![0, 0, 1]);
    });
}

#[test]
fn marks_are_positioned_under_the_base() {
    with_shaper!(shaper, font, {
        let g = shaper.shape("कु");
        assert_eq!(g.len(), 2);
        assert_eq!(g[1].x_advance, 0);
        assert!(g[1].x_offset < 0, "the sign is pulled back onto the letter");
    });
}

#[test]
fn output_is_in_hb_shape_format() {
    with_shaper!(shaper, font, {
        let text = format_glyphs(&shaper.shape("कु"));
        assert!(text.starts_with('[') && text.ends_with(']'));
        assert!(text.contains('@') && text.contains('|') && text.contains('='));
    });
}

#[test]
fn generated_words_shape_without_trouble() {
    with_shaper!(shaper, font, {
        for (word, _) in akshar_corpus::generate(5, 200) {
            let g = shaper.shape(&word);
            assert!(!g.is_empty(), "{word}");
            assert!(g.iter().all(|g| g.gid != 0), "missing glyph in {word}");
        }
    });
}

#[test]
fn render_draws_the_outlines() {
    with_shaper!(shaper, font, {
        let g = shaper.shape("कि");
        let out = svg::render(&font, &g, 64.0).unwrap();
        assert!(out.starts_with("<svg") && out.trim_end().ends_with("</svg>"));
        assert_eq!(out.matches("<path").count(), 2);
    });
}
