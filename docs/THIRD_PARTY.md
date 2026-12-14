# Third-party material

Akshar is written from scratch. Third-party projects are used **only as
checkers or test input**. Their code is never copied, translated or linked
into Akshar, and their sources are never committed to this repository.

## Where it lives

All of it goes in `third_party/`, which `.gitignore` excludes. Each project
keeps its own licence file next to its source. It reaches the workspace as a
separate upload.

| Material | Used for | Licence | Licence files to keep |
| --- | --- | --- | --- |
| HarfBuzz source | Its shaping test files; `hb-shape` as a fallback checker | MIT ("Old MIT") | `COPYING` |
| FreeType source | Fallback rendering checker | FreeType License (FTL), chosen over its GPLv2 option | `LICENSE.TXT`, `docs/FTL.TXT` |
| Noto fonts | Fonts under test | SIL Open Font License 1.1 | `OFL.txt` for each family |
| Unicode data and test files | Character tables; `LineBreakTest.txt`, `GraphemeBreakTest.txt` | Unicode License v3 | `license.txt` |

From pip, as checkers only: `uharfbuzz` (Apache 2.0), `freetype-py` (BSD),
`pypdfium2` (Apache 2.0 or BSD), SciPy (BSD).

## The test font in use today

| Item | Detail |
| --- | --- |
| Font | Noto Sans Devanagari 2.007, `NotoSansDevanagari-Regular.ttf` (unhinted) |
| Source | The `NotoSansDevanagari-v2.007` release of `github.com/notofonts/devanagari` |
| Licence | SIL Open Font License 1.1; the licence file is saved beside the font as `third_party/fonts/OFL.txt` |
| Use | Test input only: tests, `akshar shape`, `akshar render` and the HarfBuzz comparison. Akshar does not embed, subset, convert or redistribute it. |
| Fetch | `tools/fetch_test_font.sh`, or set `AKSHAR_TEST_FONT` to your own copy |

`third_party/` is in `.gitignore`, so the font cannot be committed by accident.
Tests that need it look at `AKSHAR_TEST_FONT`, then at
`third_party/fonts/NotoSansDevanagari-Regular.ttf`, and skip with a message
when neither exists. The `uharfbuzz` wheel from pip (Apache 2.0) is used only
by `tools/check/hb_reference.py`.

## HarfBuzz test fonts

HarfBuzz's code is MIT-licensed, but the fonts in its test folders come from
many sources. Before uploading, check each test font:

1. Read the copyright and licence text in its `name` table (name IDs 0, 13
   and 14).
2. Keep a test only if its font is clearly under the OFL, Apache 2.0 or MIT.
3. List every dropped test and the reason in `third_party/DROPPED_TESTS.md`.

## Test text

The shaping corpus comes from Akshar's own syllable grammar
(`crates/akshar-corpus`), so it carries no third-party licence. No copyleft
text, such as Wikipedia, is used. The corpus is test input only; it is never
used to train or evaluate any model.
