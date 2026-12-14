//! Draw shaped glyphs as an SVG picture from their TrueType outlines.

use akshar_font::{Error, Font, Glyph, Outline, Point};

/// The path data for one outline, in font units, y up.
fn path_data(outline: &Outline) -> String {
    let mut d = String::new();
    for contour in &outline.contours {
        contour_path(contour, &mut d);
    }
    d
}

fn mid(a: Point, b: Point) -> (f32, f32) {
    ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

fn num(v: f32) -> String {
    fmt(v, 2)
}

fn fmt(v: f32, places: usize) -> String {
    let s = format!("{v:.places$}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn contour_path(pts: &[Point], d: &mut String) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    // Rotate so the contour starts on an on-curve point, or on the implied
    // midpoint between two off-curve points.
    let (start, first): ((f32, f32), usize) = match pts.iter().position(|p| p.on_curve) {
        Some(i) => ((pts[i].x, pts[i].y), i + 1),
        None => (mid(pts[0], pts[n - 1]), 0),
    };
    d.push_str(&format!("M{} {}", num(start.0), num(start.1)));
    let count = if pts.iter().any(|p| p.on_curve) {
        n - 1
    } else {
        n
    };
    let mut ctrl: Option<Point> = None;
    for k in 0..count {
        let p = pts[(first + k) % n];
        match (ctrl, p.on_curve) {
            (None, true) => d.push_str(&format!("L{} {}", num(p.x), num(p.y))),
            (None, false) => ctrl = Some(p),
            (Some(c), true) => {
                d.push_str(&format!(
                    "Q{} {} {} {}",
                    num(c.x),
                    num(c.y),
                    num(p.x),
                    num(p.y)
                ));
                ctrl = None;
            }
            (Some(c), false) => {
                let m = mid(c, p);
                d.push_str(&format!(
                    "Q{} {} {} {}",
                    num(c.x),
                    num(c.y),
                    num(m.0),
                    num(m.1)
                ));
                ctrl = Some(p);
            }
        }
    }
    if let Some(c) = ctrl {
        d.push_str(&format!(
            "Q{} {} {} {}",
            num(c.x),
            num(c.y),
            num(start.0),
            num(start.1)
        ));
    }
    d.push('Z');
}

/// An SVG document drawing `glyphs` at `size` pixels per em, black on white.
pub fn render(font: &Font, glyphs: &[Glyph], size: f32) -> Result<String, Error> {
    let head = font.head()?;
    let hhea = font.hhea()?;
    let scale = size / f32::from(head.units_per_em);
    let ascent = f32::from(hhea.ascender) * scale;
    let descent = -f32::from(hhea.descender) * scale;
    let margin = size * 0.25;
    let total: i32 = glyphs.iter().map(|g| g.x_advance).sum();
    let width = total as f32 * scale + 2.0 * margin;
    let height = ascent + descent + 2.0 * margin;
    let baseline = margin + ascent;

    let mut body = String::new();
    let mut pen = 0i32;
    for g in glyphs {
        let outline = font.outline(g.gid)?;
        let d = path_data(&outline);
        if !d.is_empty() {
            let x = margin + (pen + g.x_offset) as f32 * scale;
            let y = baseline - g.y_offset as f32 * scale;
            body.push_str(&format!(
                "<path transform=\"translate({} {}) scale({} {})\" d=\"{}\"/>\n",
                num(x),
                num(y),
                fmt(scale, 6),
                fmt(-scale, 6),
                d
            ));
        }
        pen += g.x_advance;
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n\
         <rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n\
         <g fill=\"black\" fill-rule=\"nonzero\">\n{body}</g>\n</svg>\n",
        w = num(width),
        h = num(height),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f32, y: f32, on_curve: bool) -> Point {
        Point { x, y, on_curve }
    }

    #[test]
    fn straight_contours_become_lines() {
        let o = Outline {
            contours: vec![vec![
                pt(0.0, 0.0, true),
                pt(100.0, 0.0, true),
                pt(50.0, 80.5, true),
            ]],
        };
        assert_eq!(path_data(&o), "M0 0L100 0L50 80.5Z");
    }

    #[test]
    fn off_curve_points_become_quadratic_curves() {
        // Four control points and no on-curve point: a rounded diamond whose
        // start is the midpoint of the last and first points.
        let o = Outline {
            contours: vec![vec![
                pt(0.0, 10.0, false),
                pt(10.0, 20.0, false),
                pt(20.0, 10.0, false),
                pt(10.0, 0.0, false),
            ]],
        };
        let d = path_data(&o);
        assert!(d.starts_with("M5 5Q0 10 5 15"), "{d}");
        assert_eq!(d.matches('Q').count(), 4);
        assert!(d.ends_with("Z"));
    }
}
