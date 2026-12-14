//! `akshar`: command-line tools for the Akshar text engine.

use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use akshar_corpus::{Devanagari, Part};
use akshar_font::Font;
use akshar_indic::script::Script;
use akshar_indic::syllable::syllables;
use akshar_shape::{format_glyphs, svg, Shaper};

const USAGE: &str = "\
Akshar text engine

USAGE:
    akshar corpus [--script Deva] [--count N] [--seed N] [--out FILE]
    akshar syllables TEXT
    akshar font-info FONT_FILE
    akshar shape FONT_FILE TEXT
    akshar shape FONT_FILE --file WORDS_FILE
    akshar render FONT_FILE TEXT OUT.svg [--size PIXELS]

COMMANDS:
    corpus      Write generated test words, one per line, as
                <part>\\t<word>. Defaults: --count 1000 --seed 1
    syllables   Split TEXT into syllables and show each one's kind
    font-info   List a font's tables, its character map, and the lookups
                each Devanagari feature selects
    shape       Shape TEXT with a font and print glyphs the way hb-shape does:
                [gid=cluster@x,y+advance|...]. With --file, shape each line
                of WORDS_FILE (or the word after a tab) as `word<TAB>[...]`
    render      Shape TEXT and draw the glyph outlines to an SVG file.
                Default --size 96";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("corpus") => corpus(&args[1..]),
        Some("syllables") => show_syllables(&args[1..]),
        Some("font-info") => font_info(&args[1..]),
        Some("shape") => shape(&args[1..]),
        Some("render") => render(&args[1..]),
        None | Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn corpus(args: &[String]) -> Result<(), String> {
    let mut script = Script::Devanagari;
    let mut count: usize = 1000;
    let mut seed: u64 = 1;
    let mut out: Option<String> = None;

    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--script" => {
                script = Script::from_iso15924(value)
                    .ok_or_else(|| format!("unknown script `{value}`"))?
            }
            "--count" => count = value.parse().map_err(|e| format!("--count: {e}"))?,
            "--seed" => seed = value.parse().map_err(|e| format!("--seed: {e}"))?,
            "--out" => out = Some(value.clone()),
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    if script != Script::Devanagari {
        return Err(format!(
            "the {} grammar is not written yet; only Deva is available",
            script.iso15924()
        ));
    }

    let sink: Box<dyn Write> = match &out {
        Some(path) => Box::new(std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?),
        None => Box::new(io::stdout().lock()),
    };
    let mut w = BufWriter::new(sink);
    let mut g = Devanagari::new(seed);
    for _ in 0..count {
        let (word, part) = g.next_word();
        let label = match part {
            Part::Common => "common",
            Part::Cluster => "cluster",
            Part::Invalid => "invalid",
        };
        writeln!(w, "{label}\t{word}").map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())
}

fn show_syllables(args: &[String]) -> Result<(), String> {
    let text = args.join(" ");
    if text.is_empty() {
        return Err("give some text, for example: akshar syllables नमस्ते".to_string());
    }
    let chars: Vec<char> = text.chars().collect();
    for s in syllables(&chars) {
        let part: String = chars[s.start..s.end].iter().collect();
        let codes: Vec<String> = chars[s.start..s.end]
            .iter()
            .map(|&c| format!("U+{:04X}", u32::from(c)))
            .collect();
        println!("{part}\t{:?}\t{}", s.kind, codes.join(" "));
    }
    Ok(())
}

fn font_info(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("give a font file")?;
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let font = Font::parse(&data).map_err(|e| e.to_string())?;
    println!("{path}: {} tables", font.tables().len());
    for t in font.tables() {
        println!(
            "  {}  {:>9} bytes",
            String::from_utf8_lossy(&t.tag),
            t.length
        );
    }
    let cmap = font.cmap().map_err(|e| e.to_string())?;
    let sample = "कखगघङ";
    let mapped = sample
        .chars()
        .filter(|&c| cmap.glyph_id(c).is_some())
        .count();
    println!(
        "cmap format {}: {mapped} of {} sample Devanagari letters mapped",
        cmap.format(),
        sample.chars().count()
    );
    layout_summary(&font, "GSUB")?;
    layout_summary(&font, "GPOS")?;
    Ok(())
}

/// For each feature of the Devanagari script, the lookups it selects and
/// their types.
fn layout_summary(font: &Font, table: &str) -> Result<(), String> {
    let layout = if table == "GSUB" {
        font.gsub().map_err(|e| e.to_string())?.map(|t| *t.layout())
    } else {
        font.gpos().map_err(|e| e.to_string())?.map(|t| *t.layout())
    };
    let Some(layout) = layout else {
        println!("{table}: none");
        return Ok(());
    };
    println!(
        "{table}: {} lookups; features for script dev2:",
        layout.lookup_count()
    );
    for tag in layout.feature_tags() {
        let ids = layout.feature_lookups(&[*b"dev2", *b"deva"], &tag);
        if ids.is_empty() {
            continue;
        }
        let kinds: Vec<String> = ids
            .iter()
            .map(|&i| match layout.lookup(i) {
                Some(l) => format!("{i}:t{}", l.kind),
                None => format!("{i}:?"),
            })
            .collect();
        println!("  {}  {}", String::from_utf8_lossy(&tag), kinds.join(" "));
    }
    Ok(())
}

/// Read a font file. Collections (`.ttc`) use their first font.
fn load(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{path}: {e}"))
}

fn shape(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("give a font file")?;
    let data = load(path)?;
    let shaper =
        Shaper::new(Font::parse(&data).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if args.get(1).map(String::as_str) == Some("--file") {
        let words = args.get(2).ok_or("--file needs a words file")?;
        let text = std::fs::read_to_string(words).map_err(|e| format!("{words}: {e}"))?;
        let mut out = BufWriter::new(io::stdout().lock());
        for line in text.lines() {
            let word = line.rsplit('\t').next().unwrap_or("");
            if word.is_empty() {
                continue;
            }
            writeln!(out, "{word}\t{}", format_glyphs(&shaper.shape(word)))
                .map_err(|e| e.to_string())?;
        }
        return out.flush().map_err(|e| e.to_string());
    }
    let text = args[1..].join(" ");
    if text.is_empty() {
        return Err("give some text, for example: akshar shape FONT नमस्ते".to_string());
    }
    println!("{}", format_glyphs(&shaper.shape(&text)));
    Ok(())
}

fn render(args: &[String]) -> Result<(), String> {
    let mut positional = Vec::new();
    let mut size = 96.0f32;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--size" {
            let v = it.next().ok_or("--size needs a value")?;
            size = v.parse().map_err(|e| format!("--size: {e}"))?;
        } else {
            positional.push(a);
        }
    }
    let [font_path, text, out] = positional[..] else {
        return Err("usage: akshar render FONT_FILE TEXT OUT.svg [--size PIXELS]".to_string());
    };
    let data = load(font_path)?;
    let font = Font::parse(&data).map_err(|e| e.to_string())?;
    let shaper = Shaper::new(font.clone()).map_err(|e| e.to_string())?;
    let glyphs = shaper.shape(text);
    let svg = svg::render(&font, &glyphs, size).map_err(|e| e.to_string())?;
    if let Some(dir) = std::path::Path::new(out).parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(out, svg).map_err(|e| format!("{out}: {e}"))?;
    println!("{}", format_glyphs(&glyphs));
    println!("wrote {out}");
    Ok(())
}
