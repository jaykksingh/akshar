# Roadmap

## What exists now

Devanagari works from text to a drawn picture, with a real OpenType font.

- **Font reader** (`akshar-font`): table directory, including `.ttc`
  collections; `cmap` formats 4 and 12; `head`, `hhea`, `maxp`, `hmtx`;
  TrueType outlines from `glyf`/`loca` (simple and composite glyphs); `GDEF`;
  `GSUB` lookup types 1 to 6 (single, multiple, alternate, ligature, context,
  chained context); `GPOS` single and pair adjustment, context and chained
  context, mark to base, mark to ligature and mark to mark. CFF outlines
  (`OTTO` fonts) are not read yet.
- **Script data** (`akshar-indic`): script detection for nine scripts;
  Devanagari categories and vowel-sign positions; a syllable splitter.
- **Shaper** (`akshar-shape`): Devanagari only. Syllables, dotted circle for
  broken syllables, nukta composition, base consonant search, reph, half
  forms, below-base forms, pre-base vowel sign, ZWJ and ZWNJ, the Indic
  feature order (`nukt akhn rphf rkrf pref blwf abvf half pstf vatu cjct`,
  then `pres abvs blws psts haln`, then `calt clig liga rclt`), `GPOS` marks
  and cluster numbers.
- **Drawing**: glyph outlines to SVG (`akshar render`). No rasteriser yet.
- **Commands** (`akshar-cli`): `shape`, `render`, `corpus`, `syllables`,
  `font-info`.
- **Checking** (`tools/check`): `hb_reference.py` shapes a word list with
  HarfBuzz; `compare.py` lines the two outputs up and reports the match rate
  and the first mismatches.

Measured with Noto Sans Devanagari 2.007 against HarfBuzz 15 (uharfbuzz 0.57),
on words from `akshar-corpus` (common words, every consonant pair and triple
joined by a virama, and invalid sequences):

| Set | Words | Exact matches |
| --- | ---: | ---: |
| `corpus --count 200 --seed 1` | 200 | 200 |
| `corpus --count 300000 --seed 7` | 300,000 | 300,000 |
| 25 hand-typed lines of real Hindi, Marathi and Sanskrit | 25 | 24 |

The one hand-typed difference is a line that mixes Latin and Devanagari: the
reference script hands HarfBuzz the whole line as one run in the Latin script,
and Akshar does not split text into script runs yet. These numbers describe
the generator's words only. They are not HarfBuzz's own test files, and they
are not yet the stated targets.

## Next phase: Devanagari against HarfBuzz's test files

Scope:

- A runner for HarfBuzz's Devanagari shaping test files that lists every case
  as pass or fail with the first differing glyph.
- Split text into script runs, so mixed Latin and Devanagari lines shape the
  way the reference does.
- Replace the hand-written Devanagari tables with tables generated from
  Unicode's `IndicSyllabicCategory.txt` and `IndicPositionalCategory.txt`.
- Fix every mismatch the runner finds, and add a test for each.

Done when:

- 100% of HarfBuzz's Devanagari test cases give identical glyph IDs,
  clusters, advances and offsets.
- Each fixed case has a test in this repository.
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`
  and `cargo test --workspace` stay clean and under a few seconds.
