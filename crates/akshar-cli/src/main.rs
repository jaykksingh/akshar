//! `akshar`: command-line tools for the Akshar text engine.

use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use akshar_corpus::{Devanagari, Part};
use akshar_font::Font;
use akshar_indic::script::Script;
use akshar_indic::syllable::syllables;

const USAGE: &str = "\
Akshar text engine

USAGE:
    akshar corpus [--script Deva] [--count N] [--seed N] [--out FILE]
    akshar syllables TEXT
    akshar font-info FONT_FILE

COMMANDS:
    corpus      Write generated test words, one per line, as
                <part>\\t<word>. Defaults: --count 1000 --seed 1
    syllables   Split TEXT into syllables and show each one's kind
    font-info   List a font's tables and check its character map";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("corpus") => corpus(&args[1..]),
        Some("syllables") => show_syllables(&args[1..]),
        Some("font-info") => font_info(&args[1..]),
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
    Ok(())
}
