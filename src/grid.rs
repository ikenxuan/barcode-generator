use crate::readers::SourceSheet;
use std::collections::BTreeMap;

pub type Cell = (usize, usize);
pub type Edits = BTreeMap<Cell, String>;

pub fn value<'data>(sheet: &'data SourceSheet, edits: &'data Edits, cell: Cell) -> &'data str {
    edits
        .get(&cell)
        .map_or_else(|| sheet.cell(cell.0, cell.1), String::as_str)
}

pub fn copy(
    sheet: &SourceSheet,
    edits: &Edits,
    rows: std::ops::Range<usize>,
    columns: std::ops::Range<usize>,
) -> String {
    let mut text = String::new();
    for row in rows.clone() {
        if row != rows.start {
            text.push_str("\r\n");
        }
        for column in columns.clone() {
            if column != columns.start {
                text.push('\t');
            }
            let field = value(sheet, edits, (row, column));
            if field.contains(['\t', '\r', '\n', '"']) || (field.is_empty() && columns.len() == 1) {
                text.push('"');
                text.push_str(&field.replace('"', "\"\""));
                text.push('"');
            } else {
                text.push_str(field);
            }
        }
    }
    text
}

pub fn column_index(text: &str) -> Option<usize> {
    let text = text.trim();
    if text.is_empty() || text.len() > 3 || !text.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return None;
    }
    let index = text.bytes().fold(0, |result, byte| {
        result * 26 + usize::from(byte.to_ascii_uppercase() - b'A') + 1
    });
    (index <= 16384).then_some(index)
}

#[derive(Default)]
pub struct History {
    pub edits: Edits,
    undo: Vec<Edits>,
    redo: Vec<Edits>,
}

impl History {
    pub fn apply(&mut self, sheet: &SourceSheet, changes: Edits) {
        let before = self.swap(sheet, changes);
        if !before.is_empty() {
            self.redo.clear();
            self.undo.push(before);
        }
    }

    fn swap(&mut self, sheet: &SourceSheet, changes: Edits) -> Edits {
        let mut inverse = Edits::new();
        for (cell, next) in changes {
            let (row, column) = cell;
            if row >= sheet.rows.len() || column >= sheet.width() {
                continue;
            }
            let current = value(sheet, &self.edits, cell);
            if current != next {
                inverse.insert(cell, current.into());
                if next == sheet.cell(row, column) {
                    self.edits.remove(&cell);
                } else {
                    self.edits.insert(cell, next);
                }
            }
        }
        inverse
    }

    pub fn step(&mut self, sheet: &SourceSheet, redo: bool) {
        if let Some(changes) = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        } {
            let inverse = self.swap(sheet, changes);
            if redo {
                self.undo.push(inverse)
            } else {
                self.redo.push(inverse)
            }
        }
    }

    pub fn paste(
        &mut self,
        sheet: &SourceSheet,
        (row, column): Cell,
        text: &str,
    ) -> Result<(), String> {
        let mut changes = Edits::new();
        let height = sheet.rows.len().saturating_sub(row);
        let width = sheet.width().saturating_sub(column);
        if text.contains('"') {
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .delimiter(b'\t')
                .from_reader(text.as_bytes());
            for (offset, record) in reader.records().enumerate().take(height) {
                let record = record.map_err(|error| error.to_string())?;
                for (index, field) in record.iter().enumerate().take(width) {
                    changes.insert((row + offset, column + index), field.into());
                }
            }
        } else {
            for (offset, line) in text.lines().take(height).enumerate() {
                for (index, field) in line.split('\t').take(width).enumerate() {
                    changes.insert((row + offset, column + index), field.into());
                }
            }
        }
        self.apply(sheet, changes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn columns_stop_at_excel_limit() {
        for index in 1..=16384 {
            assert_eq!(
                column_index(&crate::excel::column_letter(index)),
                Some(index as usize)
            );
        }
        assert_eq!(column_index(" aa "), Some(27));
        for invalid in ["", "A1", "XFE", "中", "AAAA"] {
            assert_eq!(column_index(invalid), None);
        }
    }

    #[test]
    fn clipboard_keeps_empty_rows_and_multiline_fields() {
        let sheet = SourceSheet {
            name: "表".into(),
            rows: vec![vec!["原文".into()]; 3],
        };
        let mut history = History::default();
        history.paste(&sheet, (0, 0), "001\r\n\r\n003\r\n").unwrap();
        assert_eq!(history.edits[&(1, 0)], "");
        history.apply(&sheet, Edits::from([((0, 0), "箱\n\"整托\"\tA".into())]));
        let text = copy(&sheet, &history.edits, 0..3, 0..1);
        let mut other = History::default();
        other.paste(&sheet, (0, 0), &text).unwrap();
        assert_eq!(history.edits, other.edits);
    }

    #[test]
    fn paste_is_clipped_atomic_and_reversible() {
        let sheet = SourceSheet {
            name: "表".into(),
            rows: vec![vec!["旧".into(), "".into()]; 2],
        };
        let mut history = History::default();
        history
            .paste(&sheet, (0, 0), "新\t001\t不写入\r\n\"A\nB\"\tXYZ\r\n第三行")
            .unwrap();
        assert_eq!(history.edits.len(), 4);
        assert_eq!(history.edits[&(1, 0)], "A\nB");
        history.step(&sheet, false);
        assert!(history.edits.is_empty());
        history.step(&sheet, true);
        assert_eq!(history.edits[&(0, 1)], "001");
        history.step(&sheet, false);
        history.apply(&sheet, Edits::from([((1, 0), "另一次编辑".into())]));
        history.step(&sheet, true);
        assert_eq!(history.edits.len(), 1);
    }
}
