# Akshar

A text engine and typesetter for nine Indian scripts, written from scratch:
Devanagari, Bengali, Gurmukhi, Gujarati, Odia, Tamil, Telugu, Kannada and
Malayalam.

Akshar reads OpenType fonts, splits text into syllables, reorders and
substitutes glyphs as each font's rules require, draws glyphs from their
outlines, breaks paragraphs into lines, and writes PDFs whose text copies out
correctly. Shaping is checked glyph by glyph against HarfBuzz, and glyph
drawing pixel by pixel against FreeType.

## Status

Early. Working today:

- **Font reader:** table directory and the Unicode character map (`cmap`
  formats 4 and 12), bounds-checked with no panics on bad input.
- **Scripts:** detection for all nine scripts.
- **Devanagari:** character categories and vowel-sign positions.
- **Syllables:** a Devanagari syllable splitter, including dead consonants,
  conjuncts and broken sequences.
- **Corpus:** a seeded test-word generator. It makes common words, every
  consonant pair and triple joined by a virama, and invalid sequences.
- **Checker:** a HarfBuzz reference script with output in `hb-shape` format.

The plan and the targets are in [docs/ROADMAP.md](docs/ROADMAP.md), and the
design is in [docs/DESIGN.md](docs/DESIGN.md).

## Try it

You need Rust (stable). The crates have no external dependencies, so the
build works offline.

```sh
cargo test --workspace

# Split text into syllables
cargo run -p akshar-cli -- syllables "नमस्ते दुनिया"

# Generate test words: <part><TAB><word>
cargo run -p akshar-cli -- corpus --count 20 --seed 1

# Inspect a font
cargo run -p akshar-cli -- font-info third_party/fonts/NotoSansDevanagari-Regular.ttf
```

Reference shaping with HarfBuzz (checker only):

```sh
pip install -r tools/check/requirements.txt
cargo run -p akshar-cli -- corpus --count 1000 --out corpus/deva.txt
python3 tools/check/hb_reference.py third_party/fonts/NotoSansDevanagari-Regular.ttf corpus/deva.txt
```

## Third-party material

HarfBuzz, FreeType, the Noto fonts and Unicode data are used only as checkers
and test input. They live in `third_party/`, which is never committed. See
[docs/THIRD_PARTY.md](docs/THIRD_PARTY.md).

## License

MIT. See [LICENSE](LICENSE).
