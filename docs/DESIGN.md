# Design

## Why Indian scripts are hard

In Latin text, one character usually becomes one glyph, left to right. In
Indian scripts, the shaper has to rebuild each syllable:

- **Reordering:** the vowel sign for *i* (ि) is typed after its consonant but
  drawn before it: क + ि becomes कि.
- **Conjuncts:** consonants joined by a virama (्) merge into one shape:
  क + ् + ष becomes क्ष.
- **Half forms:** a consonant before another often loses its stem: स्त.
- **Reph:** ra + virama at the start of a syllable becomes a hook above the
  end of the syllable: र + ् + म becomes र्म.
- **Below-base forms and marks:** some consonants and vowel signs attach
  below or above the base glyph, positioned by rules in the font.

The font supplies the shapes and the rules. The shaper's job is to split text
into syllables, reorder each one, apply the font's rules in the order the
OpenType Indic specification sets, and position the marks.

## Pipeline

```
text ─► segment by script ─► syllables ─► reorder ─► GSUB features ─► GPOS ─► glyph run
                                                                         │
                     PDF ◄── pages ◄── lines ◄── paragraph breaking ◄────┘
                                                    │
                                     rasteriser ◄───┘ (playground and checks)
```

## Crates

| Crate | Role |
| --- | --- |
| `akshar-font` | OpenType reader: table directory, `cmap`; next the metric, outline and layout tables. Zero-copy and bounds-checked. |
| `akshar-indic` | Script detection, character categories and vowel-sign positions, syllable splitting; next reordering and the shaper. |
| `akshar-corpus` | Seeded syllable-grammar generator for test words. |
| `akshar-cli` | The `akshar` command: `corpus`, `syllables`, `font-info`. |

Planned: `akshar-raster` (glyph drawing), `akshar-layout` (line breaking and
pages), `akshar-pdf` (PDF writer), and a `web/` playground.

## Checking

Every claim is checked against an independent reference:

| What | Reference |
| --- | --- |
| Shaping | HarfBuzz: `uharfbuzz` from pip, or `hb-shape` built from source |
| Glyph drawing | FreeType: `freetype-py` from pip, or built from source |
| Line and grapheme breaking | Unicode's own test files |
| PDF validity | `qpdf --check`, Chrome, LibreOffice |
| Copy-paste text | pypdfium2, plus Akshar's own decoder |

The output format for shaping is `hb-shape`'s, without glyph names, so two
outputs compare as text:

```
word<TAB>[gid=cluster@x_offset,y_offset+x_advance|...]
```

## Sources

The shaper is written from the public OpenType specification and its
script-development guides for the Indian scripts, and from the Unicode
Standard. It is not translated from any other engine. See
[THIRD_PARTY.md](THIRD_PARTY.md) for how checker sources are kept separate.
