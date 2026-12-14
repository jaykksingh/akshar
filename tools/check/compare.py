"""Compare Akshar's shaping with HarfBuzz's, word by word.

Usage:
    python3 tools/check/compare.py CORPUS AKSHAR_OUT HARFBUZZ_OUT [--show N]

CORPUS is the file written by `akshar corpus` (`part<TAB>word`). The two
output files are `akshar shape FONT --file CORPUS` and
`tools/check/hb_reference.py FONT CORPUS`. Prints the match rate overall and
for each corpus part, then the first mismatches in each part.
"""

import sys
from collections import defaultdict


def main(argv):
    show = 5
    if "--show" in argv:
        i = argv.index("--show")
        show = int(argv[i + 1])
        del argv[i : i + 2]
    if len(argv) != 4:
        print(__doc__, file=sys.stderr)
        return 2
    with open(argv[1], encoding="utf-8") as f:
        corpus = [l.rstrip("\n").split("\t") for l in f if l.strip()]
    with open(argv[2], encoding="utf-8") as f:
        ours = [l.rstrip("\n") for l in f]
    with open(argv[3], encoding="utf-8") as f:
        theirs = [l.rstrip("\n") for l in f]
    if not (len(corpus) == len(ours) == len(theirs)):
        print(
            f"line counts differ: corpus {len(corpus)}, akshar {len(ours)}, "
            f"harfbuzz {len(theirs)}",
            file=sys.stderr,
        )
        return 1

    total = defaultdict(int)
    same = defaultdict(int)
    bad = defaultdict(list)
    for (part, *_), a, b in zip(corpus, ours, theirs):
        total[part] += 1
        if a == b:
            same[part] += 1
        else:
            bad[part].append((a, b))
    n, ok = sum(total.values()), sum(same.values())
    print(f"all     {ok}/{n}  {100.0 * ok / max(n, 1):.1f}%")
    for part in sorted(total):
        print(
            f"{part:<7} {same[part]}/{total[part]}  "
            f"{100.0 * same[part] / total[part]:.1f}%"
        )
    for part in sorted(bad):
        print(f"\nfirst mismatches in {part}:")
        for a, b in bad[part][:show]:
            word = a.split("\t")[0]
            print(f"  {word}  U+{'/'.join(f'{ord(c):04X}' for c in word)}")
            print(f"    akshar    {a.split(chr(9))[1]}")
            print(f"    harfbuzz  {b.split(chr(9))[1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
