//! Sign lettering: a tiny pixel font, capitals, digits, space, "-", ".", "!" and "?", 5 pixels tall
//! and mostly 3 wide, laid out to fill a box as big as it can in up to 3 lines, as the old client
//! letters signs (`world/pixelFont.js`).

const GLYPH_PX: i64 = 5;
const LINE_GAP_PX: i64 = 1;
const MAX_TEXT: usize = 32;
const SPACE_PX: i64 = 2;

/// Each character's rows, top first, "#" for ink.
fn glyph(c: char) -> Option<[&'static str; 5]> {
    Some(match c {
        'A' => [".#.", "#.#", "###", "#.#", "#.#"],
        'B' => ["##.", "#.#", "##.", "#.#", "##."],
        'C' => [".##", "#..", "#..", "#..", ".##"],
        'D' => ["##.", "#.#", "#.#", "#.#", "##."],
        'E' => ["###", "#..", "##.", "#..", "###"],
        'F' => ["###", "#..", "##.", "#..", "#.."],
        'G' => [".##", "#..", "#.#", "#.#", ".##"],
        'H' => ["#.#", "#.#", "###", "#.#", "#.#"],
        'I' => ["###", ".#.", ".#.", ".#.", "###"],
        'J' => ["..#", "..#", "..#", "#.#", ".#."],
        'K' => ["#.#", "#.#", "##.", "#.#", "#.#"],
        'L' => ["#..", "#..", "#..", "#..", "###"],
        'M' => ["#...#", "##.##", "#.#.#", "#...#", "#...#"],
        'N' => ["#..#", "##.#", "#.##", "#..#", "#..#"],
        'O' => [".#.", "#.#", "#.#", "#.#", ".#."],
        'P' => ["##.", "#.#", "##.", "#..", "#.."],
        'Q' => [".#.", "#.#", "#.#", "##.", ".##"],
        'R' => ["##.", "#.#", "##.", "#.#", "#.#"],
        'S' => [".##", "#..", ".#.", "..#", "##."],
        'T' => ["###", ".#.", ".#.", ".#.", ".#."],
        'U' => ["#.#", "#.#", "#.#", "#.#", "###"],
        'V' => ["#.#", "#.#", "#.#", "#.#", ".#."],
        'W' => ["#...#", "#...#", "#.#.#", "##.##", "#...#"],
        'X' => ["#.#", "#.#", ".#.", "#.#", "#.#"],
        'Y' => ["#.#", "#.#", ".#.", ".#.", ".#."],
        'Z' => ["###", "..#", ".#.", "#..", "###"],
        '0' => ["###", "#.#", "#.#", "#.#", "###"],
        '1' => [".#.", "##.", ".#.", ".#.", "###"],
        '2' => ["##.", "..#", ".#.", "#..", "###"],
        '3' => ["##.", "..#", ".#.", "..#", "##."],
        '4' => ["#.#", "#.#", "###", "..#", "..#"],
        '5' => ["###", "#..", "##.", "..#", "##."],
        '6' => [".##", "#..", "###", "#.#", "###"],
        '7' => ["###", "..#", "..#", ".#.", ".#."],
        '8' => ["###", "#.#", "###", "#.#", "###"],
        '9' => ["###", "#.#", "###", "..#", "##."],
        '-' => ["...", "...", "###", "...", "..."],
        '.' => [".", ".", ".", ".", "#"],
        '!' => ["#", "#", "#", ".", "#"],
        '?' => ["##.", "..#", ".#.", "...", ".#."],
        _ => return None,
    })
}

/// Text as the font can show it: capitals, its characters only, single spaces, at most 32.
pub fn sign_text(text: &str) -> String {
    let kept: String = text
        .to_uppercase()
        .chars()
        .filter(|&c| c == ' ' || glyph(c).is_some())
        .collect();
    let words: Vec<&str> = kept.split(' ').filter(|w| !w.is_empty()).collect();
    words
        .join(" ")
        .chars()
        .take(MAX_TEXT)
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn char_px(c: char) -> i64 {
    match c {
        ' ' => SPACE_PX,
        c => glyph(c).map_or(0, |g| g[0].len() as i64),
    }
}

fn line_px(line: &str) -> i64 {
    line.chars().map(char_px).sum::<i64>() + (line.chars().count() as i64 - 1).max(0)
}

/// The words in `count` lines, as even as greedy filling makes them.
fn wrap(words: &[&str], count: usize) -> Vec<String> {
    let total = line_px(&words.join(" ")) as f64;
    let mut lines: Vec<String> = Vec::new();
    let mut line: Vec<&str> = Vec::new();
    for &word in words {
        let tried = [line.as_slice(), &[word]].concat().join(" ");
        if !line.is_empty() && line_px(&tried) as f64 > total / count as f64 && lines.len() < count - 1 {
            lines.push(line.join(" "));
            line = vec![word];
        } else {
            line.push(word);
        }
    }
    lines.push(line.join(" "));
    lines
}

/// Text laid out on a grid covering a box: the grid's columns and rows, and the pixels its ink
/// covers, (0, 0) the top left.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub cols: i64,
    pub rows: i64,
    pub on: Vec<[i64; 2]>,
}

/// The text laid out to fill a box `width` by `height` (any units) as big as it can, with a pixel
/// of margin all round, in up to 3 lines.
pub fn layout_text(text: &str, width: f64, height: f64) -> Layout {
    let said = sign_text(text);
    let words: Vec<&str> = said.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() || width <= 0.0 || height <= 0.0 {
        return Layout {
            cols: 1,
            rows: 1,
            on: Vec::new(),
        };
    }
    let mut best: Option<(Vec<String>, f64)> = None;
    for count in 1..=words.len().min(3) {
        let lines = wrap(&words, count);
        let wide = lines.iter().map(|l| line_px(l)).max().unwrap_or(0) + 2;
        let tall = count as i64 * (GLYPH_PX + LINE_GAP_PX) - LINE_GAP_PX + 2;
        let px = (width / wide as f64).min(height / tall as f64);
        if best.as_ref().is_none_or(|b| px > b.1) {
            best = Some((lines, px));
        }
    }
    let (lines, px) = best.expect("at least one word");
    let round = |x: f64| ((x + 0.5).floor() as i64).max(1);
    let (cols, rows) = (round(width / px), round(height / px));
    let tall = lines.len() as i64 * (GLYPH_PX + LINE_GAP_PX) - LINE_GAP_PX;
    let mut on = Vec::new();
    for (l, line) in lines.iter().enumerate() {
        let mut x = (cols - line_px(line)).div_euclid(2);
        let y = (rows - tall).div_euclid(2) + l as i64 * (GLYPH_PX + LINE_GAP_PX);
        for c in line.chars() {
            for (j, row) in glyph(c).into_iter().flatten().enumerate() {
                for (i, p) in row.chars().enumerate() {
                    if p == '#' {
                        on.push([x + i as i64, y + j as i64]);
                    }
                }
            }
            x += char_px(c) + 1;
        }
    }
    Layout { cols, rows, on }
}

impl Layout {
    /// Its grid as RGBA bytes, top row first: `ink` where it's on, clear elsewhere.
    pub fn rgba(&self, ink: [u8; 3]) -> Vec<u8> {
        let (cols, rows) = (self.cols as usize, self.rows as usize);
        let mut out = vec![0u8; cols * rows * 4];
        for &[x, y] in &self.on {
            if (0..self.cols).contains(&x) && (0..self.rows).contains(&y) {
                out[(y as usize * cols + x as usize) * 4..][..4]
                    .copy_from_slice(&[ink[0], ink[1], ink[2], 255]);
            }
        }
        out
    }
}
