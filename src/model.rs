use crate::readers::SourceSheet;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarcodeFormat {
    #[default]
    Code128,
    Ean13,
    Ean8,
    Upca,
    Code39,
    Itf,
    Itf14,
    Qr,
}

impl BarcodeFormat {
    pub const ALL: [Self; 8] = [
        Self::Code128,
        Self::Ean13,
        Self::Ean8,
        Self::Upca,
        Self::Code39,
        Self::Itf,
        Self::Itf14,
        Self::Qr,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Code128 => "Code 128",
            Self::Ean13 => "EAN-13",
            Self::Ean8 => "EAN-8",
            Self::Upca => "UPC-A",
            Self::Code39 => "Code 39",
            Self::Itf => "ITF",
            Self::Itf14 => "ITF-14",
            Self::Qr => "QR 码",
        }
    }

    pub fn is_ean_family(self) -> bool {
        matches!(self, Self::Ean13 | Self::Ean8 | Self::Upca)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarcodeStyle {
    pub height: u32,
    pub xdim: u32,
    pub font_size: u32,
    pub show_text: bool,
    pub foreground: String,
    pub background: String,
}

impl Default for BarcodeStyle {
    fn default() -> Self {
        Self {
            height: 80,
            xdim: 2,
            font_size: 18,
            show_text: true,
            foreground: "#000000".into(),
            background: "#FFFFFF".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub data_column: usize,
    pub output_column: usize,
    pub start_row: usize,
    pub end_row: Option<usize>,
    pub format: BarcodeFormat,
    pub style: BarcodeStyle,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            data_column: 1,
            output_column: 2,
            start_row: 1,
            end_row: None,
            format: BarcodeFormat::default(),
            style: BarcodeStyle::default(),
        }
    }
}

impl Settings {
    pub fn validate(&self, sheet: &SourceSheet, excel: bool) -> Result<(), String> {
        if sheet.rows.is_empty() {
            return Err("工作表为空".into());
        }
        if !(1..=sheet.width()).contains(&self.data_column) {
            return Err(format!("请选择已有的数据列（共 {} 列）", sheet.width()));
        }
        if excel
            && (!(1..=16384).contains(&self.output_column)
                || self.output_column == self.data_column)
        {
            return Err("请选择与数据列不同的输出列（A–XFD）".into());
        }
        if !(1..=sheet.rows.len()).contains(&self.start_row)
            || self.end_row.is_some_and(|end| end < self.start_row)
        {
            return Err(format!("请检查起止行（共 {} 行）", sheet.rows.len()));
        }
        self.style.validate()
    }

    pub fn includes(&self, row: usize) -> bool {
        row + 1 >= self.start_row && self.end_row.is_none_or(|end| row < end)
    }
}

#[derive(Clone)]
pub enum Destination {
    Excel(PathBuf),
    Png(PathBuf),
}

pub struct Progress {
    pub message: &'static str,
    pub current: usize,
    pub total: usize,
}

#[derive(Debug)]
pub struct RowError {
    pub row: usize,
    pub value: String,
    pub error: String,
}

#[derive(Debug)]
pub struct GenerateResult {
    pub total_rows: usize,
    pub success: usize,
    pub failed: Vec<RowError>,
    pub output_path: PathBuf,
    pub degraded: bool,
}
