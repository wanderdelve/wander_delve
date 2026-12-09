//! Tables for the tools' reports, their columns lined up.

use std::io::{self, Write};

/// Rows of cells, printed with each column as wide as its widest cell and two spaces between.
#[derive(Default)]
pub struct Table {
    rows: Vec<Vec<String>>,
    /// Lines the cells up on their right, as numbers read best; else on their left.
    right: bool,
}

impl Table {
    /// A table whose cells line up on their right.
    pub fn right() -> Table {
        Table {
            rows: Vec::new(),
            right: true,
        }
    }

    /// A table whose cells line up on their left.
    pub fn left() -> Table {
        Table::default()
    }

    pub fn row<S: Into<String>>(&mut self, cells: impl IntoIterator<Item = S>) {
        self.rows.push(cells.into_iter().map(Into::into).collect());
    }

    pub fn print(&self, out: &mut dyn Write) -> io::Result<()> {
        let columns = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        let widths: Vec<usize> = (0..columns)
            .map(|c| {
                self.rows
                    .iter()
                    .filter_map(|r| r.get(c))
                    .map(|s| s.chars().count())
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        for row in &self.rows {
            let mut line = String::new();
            for (cell, width) in row.iter().zip(&widths) {
                let pad = " ".repeat(width - cell.chars().count());
                if self.right {
                    line.push_str(&format!("{pad}{cell}  "));
                } else {
                    line.push_str(&format!("{cell}{pad}  "));
                }
            }
            writeln!(out, "{}", line.trim_end())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_line_up() {
        let mut t = Table::right();
        t.row(["", "median"]);
        t.row(["dps", "4.5"]);
        let mut out = Vec::new();
        t.print(&mut out).expect("a table");
        assert_eq!(
            String::from_utf8(out).expect("text"),
            "     median\ndps     4.5\n"
        );
        let mut t = Table::left();
        t.row(["a", "bb"]);
        t.row(["ccc", "d"]);
        let mut out = Vec::new();
        t.print(&mut out).expect("a table");
        assert_eq!(String::from_utf8(out).expect("text"), "a    bb\nccc  d\n");
    }
}
