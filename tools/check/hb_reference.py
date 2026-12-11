"""Reference shaping with HarfBuzz, for checking Akshar's output.

Reads words (one per line, optionally "<part>\t<word>" as written by
`akshar corpus`), shapes each with HarfBuzz through uharfbuzz, and prints one
line per word in hb-shape's format without glyph names:

    word<TAB>[gid=cluster@x_offset,y_offset+x_advance|...]

Offsets appear only when non-zero, as in hb-shape. Akshar's shaper prints the
same format, so the two outputs can be compared line by line.

Usage:
    python3 tools/check/hb_reference.py FONT_FILE WORDS_FILE > reference.txt

HarfBuzz is used only as a checker; no HarfBuzz code goes into Akshar.
"""

import sys


def format_glyphs(infos, positions):
    parts = []
    for info, pos in zip(infos, positions):
        s = f"{info.codepoint}={info.cluster}"
        if pos.x_offset or pos.y_offset:
            s += f"@{pos.x_offset},{pos.y_offset}"
        s += f"+{pos.x_advance}"
        if pos.y_advance:
            s += f",{pos.y_advance}"
        parts.append(s)
    return "[" + "|".join(parts) + "]"


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        import uharfbuzz as hb
    except ImportError:
        print(
            "uharfbuzz is not installed. Install it from the pip mirror, or build "
            "hb-shape from third_party/harfbuzz (see docs/THIRD_PARTY.md).",
            file=sys.stderr,
        )
        return 1

    font_path, words_path = argv[1], argv[2]
    with open(font_path, "rb") as f:
        face = hb.Face(hb.Blob(f.read()))
    font = hb.Font(face)

    with open(words_path, encoding="utf-8") as f:
        for line in f:
            word = line.rstrip("\n").split("\t")[-1]
            if not word:
                continue
            buf = hb.Buffer()
            buf.add_str(word)
            buf.guess_segment_properties()
            hb.shape(font, buf, {})
            print(f"{word}\t{format_glyphs(buf.glyph_infos, buf.glyph_positions)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
