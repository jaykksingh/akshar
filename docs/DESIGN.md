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
text -> syllables -> glyphs -> feature masks -> GSUB (basic features)
     -> reorder (reph, pre-base vowel sign) -> GSUB (the rest) -> GPOS
     -> positioned glyphs -> SVG outlines
```

1. **Characters to items.** A consonant and nukta become one letter when the
   font has it. Each mark joins the cluster of the character before it.
2. **Syllables.** `akshar-indic` splits the text. A broken syllable gets a
   dotted circle in front.
3. **Roles and masks.** For each syllable the shaper finds the base consonant
   (the last consonant that has no below-base or post-base form after a
   virama, tested by running the font's own `blwf`, `pstf` and `pref`
   lookups). It marks the reph, the pre-base vowel sign, and which glyphs each
   feature may touch.
4. **Basic features,** one at a time, in the order the specification gives.
   Lookups never match across a syllable boundary.
5. **Reordering.** The pre-base vowel sign moves before the base (after the
   last virama that is still showing). The reph moves after the base and the
   vowel signs that follow it, or after a virama that is still showing.
   Clusters merge across each move.
6. **Remaining `GSUB` features,** then advances from `hmtx`, then `GPOS`.
   Mark attachments become offsets last, once every advance is known.

## Crates

| Crate | Role |
| --- | --- |
| `akshar-font` | OpenType reader: table directory and collections, `cmap`, metrics, `glyf` outlines, `GDEF`, `GSUB`, `GPOS`. Reads borrow the font bytes and are bounds-checked; bad fonts give errors or no match, never a panic. |
| `akshar-indic` | Script detection, Devanagari character categories and vowel-sign positions, syllable splitting. |
| `akshar-shape` | The Devanagari shaper and the SVG drawing of glyph outlines. |
| `akshar-corpus` | Seeded syllable-grammar generator for test words. |
| `akshar-cli` | The `akshar` command: `shape`, `render`, `corpus`, `syllables`, `font-info`. |

## Checking

Shaping is compared with HarfBuzz, used only as a checker (`uharfbuzz` from
pip). The output format is `hb-shape`'s, without glyph names, so two outputs
compare as text:

```
word<TAB>[gid=cluster@x_offset,y_offset+x_advance|...]
```

`tools/check/compare.py` reports the match rate and lists mismatches.

## Sources

The shaper is written from the public OpenType specification and its
script-development guides for the Indian scripts, and from the Unicode
Standard. It is not translated from any other engine. See
[THIRD_PARTY.md](THIRD_PARTY.md) for how checker sources and test fonts are
kept separate.
