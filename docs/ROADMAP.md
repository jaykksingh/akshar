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

## Next phase: Devanagari against HarfBuzz's own tests

Scope:

- A runner (`akshar hbtest`) for HarfBuzz's Devanagari `.tests` files. It
  prints every case as pass or fail with the first differing glyph, and reads
  glyph names from the font's `post` table.
- A licence audit of the test fonts. Cases whose font is not clearly under a
  permissive licence are dropped and listed in `third_party/DROPPED_TESTS.md`.
- Devanagari character tables generated from Unicode's
  `IndicSyllabicCategory.txt` and `IndicPositionalCategory.txt`, replacing the
  hand-written ones, with a test that lists every difference.
- A fix and a regression test for every failing case.
- Script runs, so mixed Latin and Devanagari lines shape the way the
  reference does.
- A mismatch report sorted by cause for generated words in Noto Sans and Noto
  Serif Devanagari.

Done when:

- 100% of the kept HarfBuzz Devanagari cases give identical glyph IDs,
  clusters, advances and offsets, with the kept and dropped counts reported.
- The generated tables agree with the Unicode data on every code point in
  U+0900 to U+097F and U+1CD0 to U+1CFF.
- 100 mixed-script lines match the per-run HarfBuzz reference.
- At least 99.9% of 1,000,000 generated words in Noto Sans Devanagari match
  HarfBuzz, with every mismatch listed by cause; the match rate on 100,000
  words in Noto Serif Devanagari is reported.
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`
  and `cargo test --workspace` stay clean, and the tests run in under 10
  seconds.
