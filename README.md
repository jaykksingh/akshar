# Akshar

A text engine for Indian scripts, written from scratch in Rust with no
external crates. Today it takes Devanagari text and a real OpenType font, and
gives back shaped glyphs and a drawn picture. Shaping is checked glyph by
glyph against HarfBuzz.

The code also detects all nine target scripts (Devanagari, Bengali, Gurmukhi,
Gujarati, Odia, Tamil, Telugu, Kannada and Malayalam), but only Devanagari is
shaped.

## What works today

- **Font reader:** table directory (including `.ttc` collections), `cmap`
  formats 4 and 12, `head`, `hhea`, `maxp`, `hmtx`, TrueType `glyf`/`loca`
  outlines, `GDEF`, `GSUB` (lookup types 1 to 6) and `GPOS` (single, pair,
  context, mark to base, mark to ligature, mark to mark). Bounds-checked, no
  panics on bad input. CFF outlines are not read yet.
- **Devanagari shaper:** syllables, dotted circle for broken text, reph, half
  forms, below-base forms, pre-base vowel signs, conjuncts, ZWJ and ZWNJ,
  the Indic feature order, mark positioning, cluster numbers.
- **Drawing:** glyph outlines to SVG.
- **Corpus:** a seeded test-word generator (common words, every consonant
  pair and triple joined by a virama, invalid sequences).
- **Checker:** HarfBuzz reference script and a comparison script.

What is not done is listed in [docs/ROADMAP.md](docs/ROADMAP.md).

## Try it (about five minutes)

You need Rust (stable), `curl` and `unzip`. The crates have no dependencies,
so the build works offline once the font is in place.

**1. Get the test font.** Noto Sans Devanagari is under the SIL Open Font
License 1.1. It is test input only: `third_party/` is git-ignored and the font
is never committed or redistributed.

```sh
tools/fetch_test_font.sh
# wrote third_party/fonts/NotoSansDevanagari-Regular.ttf and third_party/fonts/OFL.txt
```

To use another copy, set `AKSHAR_TEST_FONT=/path/to/font.ttf` when running
tests. Tests that need the font skip with a message when it is missing.

**2. Run the tests.**

```sh
cargo test --workspace
```

**3. Shape text.** The output is `hb-shape`'s format without glyph names:
`gid=cluster@x,y+advance`, offsets shown only when not zero.

```sh
FONT=third_party/fonts/NotoSansDevanagari-Regular.ttf
cargo run -q -p akshar-cli -- shape $FONT "नमस्ते"
# [75=0+555|80=1+598|256=2+389|71=4+570|40=4+0]
cargo run -q -p akshar-cli -- shape $FONT "कि"
# [545=0+259|56=0+768]
cargo run -q -p akshar-cli -- shape $FONT "र्कि"
# [590=0+259|56=0+768|785=0+0]
```

The vowel sign for *i* comes first in the glyph list, though it is typed
last. The reph in the third example is the final glyph, after the consonant.

**4. Draw it.**

```sh
cargo run -q -p akshar-cli -- render $FONT "हिन्दी र्कि क्षत्रिय कुं" out/hello.svg
# [544=0+259|88=0+531|245=2+309|...]
# wrote out/hello.svg
```

Open `out/hello.svg` in a browser. `--size 48` changes the pixel size.

**5. Compare with HarfBuzz.** This needs Python with a `uharfbuzz` wheel
(checker only; nothing from it is linked into Akshar).

```sh
python3 -m venv .venv && .venv/bin/pip install uharfbuzz
mkdir -p corpus
cargo run -q --release -p akshar-cli -- corpus --count 200 --seed 1 --out corpus/deva.txt
cargo run -q --release -p akshar-cli -- shape $FONT --file corpus/deva.txt > corpus/akshar.txt
.venv/bin/python tools/check/hb_reference.py $FONT corpus/deva.txt > corpus/hb.txt
.venv/bin/python tools/check/compare.py corpus/deva.txt corpus/akshar.txt corpus/hb.txt
# all     200/200  100.0%
# cluster 53/53  100.0%
# common  134/134  100.0%
# invalid 13/13  100.0%
```

Change `--count` and `--seed` for other sets. 300,000 words from seed 7 also
match exactly. These are the generator's words, set in one font; they are not
HarfBuzz's own test files, which come next (see the roadmap).

Other commands:

```sh
cargo run -q -p akshar-cli -- syllables "नमस्ते दुनिया"
cargo run -q -p akshar-cli -- corpus --count 20 --seed 1
cargo run -q -p akshar-cli -- font-info $FONT   # tables, cmap, the lookups each feature selects
```

## Third-party material

HarfBuzz and the Noto fonts are used only as checkers and test input, and they
live in git-ignored places. See [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md).
The design is in [docs/DESIGN.md](docs/DESIGN.md).

## License

MIT. See [LICENSE](LICENSE).
