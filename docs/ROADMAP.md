# Roadmap

## Done when

1. Shaping output (glyph IDs, clusters, advances and offsets, exactly as
   `hb-shape` prints them) matches HarfBuzz on 100% of its Devanagari test
   cases first, then on its test cases for the other eight scripts.
2. On one million generated words per script, set in the Noto fonts, at least
   99.9% match HarfBuzz exactly, and every mismatch is listed and sorted by
   cause.
3. The corpus exercises every substitution and positioning rule in each Noto
   font at least once, shown by a coverage report.
4. Line breaking passes all of Unicode's `LineBreakTest.txt`; syllable and
   grapheme splitting passes `GraphemeBreakTest.txt`.
5. Glyphs drawn with hinting off match FreeType's unhinted rendering within
   one grey level on 99% of pixels, at 9 to 72 px.
6. PDFs pass `qpdf --check`, open in Chrome and LibreOffice, and copy out
   their original Unicode text (checked with pypdfium2 and Akshar's own
   decoder for ToUnicode and ActualText).
7. A 200-page mixed-script book typesets in under 10 seconds, and repeated
   runs give byte-identical PDFs.

## Sessions

### 0. Basic setup (done)

- Cargo workspace: `akshar-font`, `akshar-indic`, `akshar-corpus`,
  `akshar-cli`. No external crates.
- Font reader: table directory and `cmap` formats 4 and 12.
- Script detection for the nine scripts, a first Devanagari character table,
  and a Devanagari syllable splitter.
- Seeded Devanagari corpus generator: common words, an exhaustive walk of
  consonant pairs and triples, and invalid sequences.
- HarfBuzz reference script (`tools/check/hb_reference.py`).

### 1. Checkers, grammar and font reader

- Checkers running from pip, or built from `third_party/`.
- Runner for HarfBuzz's test files, listing each case as pass or fail.
- Character tables generated from Unicode's IndicSyllabicCategory and
  IndicPositionalCategory files.
- Font reader: `head`, `hhea`, `hmtx`, `maxp`, `glyf`/`loca`, `GDEF`, and the
  GSUB and GPOS lookups that Indic fonts use most.

### 2. Devanagari shaper

- Reph, half forms, pre-base vowel signs, conjuncts and below-base forms, the
  Indic feature order, and mark positioning.
- Dotted-circle insertion for broken syllables.
- Target: 100% of HarfBuzz's Devanagari test cases.

### 3. The other eight scripts

- Grammars and character tables for Bengali, Gurmukhi, Gujarati, Odia,
  Tamil, Telugu, Kannada and Malayalam.
- Million-word runs with mismatch reports sorted by cause, and rule coverage.

### 4. Glyph drawing and text segmentation

- Outline flattening and an exact-area anti-aliased fill, checked against
  FreeType.
- Unicode line and grapheme breaking.

### 5. Typesetter

- Line breaking that respects syllables, justification, page layout, and
  mixed Indian and Latin scripts.

### 6. PDF, playground and benchmarks

- PDF writer with font subsetting, ToUnicode and ActualText.
- Browser playground (WebAssembly) showing each shaping step.
- Benchmark dashboard.
