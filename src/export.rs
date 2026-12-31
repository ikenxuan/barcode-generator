use crate::{
    barcode, excel,
    grid::{self, Edits},
    model::*,
    readers::{self, SourceBook, SourceSheet},
};
use rayon::prelude::*;
use rust_xlsxwriter::{Format, FormatAlign, Image, Workbook, XlsxError};
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

struct Picture {
    row: usize,
    bytes: Vec<u8>,
}

pub fn generate(
    book: &SourceBook,
    sheet_index: usize,
    edits: &Edits,
    settings: &Settings,
    destination: Destination,
    mut progress: impl FnMut(Progress),
) -> Result<GenerateResult, String> {
    let sheet = book.sheet(sheet_index)?;
    let excel_mode = matches!(destination, Destination::Excel(_));
    settings.validate(sheet, excel_mode)?;
    let output_path = match destination {
        Destination::Excel(path) => excel_path(path, &book.path)?,
        Destination::Png(path) => {
            fs::create_dir_all(&path).map_err(|error| format!("创建目录失败：{error}"))?;
            path
        }
    };
    let end = settings
        .end_row
        .unwrap_or(sheet.rows.len())
        .min(sheet.rows.len());
    let jobs: Vec<_> = (settings.start_row - 1..end)
        .filter_map(|row| {
            let value = grid::value(sheet, edits, (row, settings.data_column - 1));
            (!value.trim().is_empty()).then_some((row, value))
        })
        .collect();
    let total = jobs.len();
    if total == 0 {
        return Err("指定范围内没有数据".into());
    }
    let mut failed = Vec::new();
    let mut pictures = Vec::new();
    let message = if excel_mode {
        "正在渲染条码"
    } else {
        "正在导出 PNG"
    };
    let mut completed = 0;
    for batch in jobs.chunks(256) {
        progress(Progress {
            message,
            current: completed,
            total,
        });
        let rendered: Vec<_> = batch
            .par_iter()
            .map(|&(row, value)| {
                let bytes = barcode::render_png(value, settings.format, &settings.style)?;
                if excel_mode {
                    Ok(Some(Picture { row, bytes }))
                } else {
                    let name = png_name(row + 1, value);
                    let path = output_path.join(name);
                    if path.is_symlink() {
                        return Err("目标是符号链接，已跳过".into());
                    }
                    fs::write(path, bytes).map_err(|error| format!("写入 PNG 失败：{error}"))?;
                    Ok(None)
                }
            })
            .collect();
        for (&(row, value), result) in batch.iter().zip(rendered) {
            match result {
                Ok(Some(picture)) => pictures.push(picture),
                Ok(None) => (),
                Err(error) => failed.push(RowError {
                    row: row + 1,
                    value: value.into(),
                    error,
                }),
            }
        }
        completed += batch.len();
    }
    let mut degraded = false;
    if excel_mode {
        progress(Progress {
            message: "正在写入工作簿",
            current: total,
            total,
        });
        let parent = output_path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let temp = tempfile::Builder::new()
            .suffix(".xlsx")
            .tempfile_in(parent)
            .map_err(|error| error.to_string())?
            .into_temp_path();
        let path = temp.to_str().ok_or("无法识别临时路径")?;
        let is_xlsx = readers::is_xlsx(&book.path);
        let original = if is_xlsx {
            excel::open(&book.path).ok().filter(|workbook| {
                workbook
                    .sheet(sheet_index)
                    .is_ok_and(|page| page.name() == sheet.name)
            })
        } else {
            None
        };
        if let Some(mut workbook) = original {
            let page = workbook
                .sheet_mut(sheet_index)
                .map_err(|error| error.to_string())?;
            for (&(row, column), value) in edits {
                page.cell_mut((column as u32 + 1, row as u32 + 1))
                    .set_value_string(value);
            }
            let (width, height) = dimensions(&pictures);
            if !pictures.is_empty() {
                page.column_dimension_mut(&excel::column_letter(settings.output_column as u32))
                    .set_width(width as f64 / 7.0);
            }
            for picture in pictures {
                use umya_spreadsheet::structs::{
                    HorizontalAlignmentValues, VerticalAlignmentValues,
                };
                let row = picture.row as u32 + 1;
                excel::embed_png(
                    page,
                    settings.output_column as u32,
                    row,
                    &picture.bytes,
                    width,
                    height,
                );
                let align = page
                    .style_mut((settings.data_column as u32, row))
                    .alignment_mut();
                align.set_horizontal(HorizontalAlignmentValues::Center);
                align.set_vertical(VerticalAlignmentValues::Center);
                page.row_dimension_mut(row).set_height(height as f64 * 0.75);
            }
            excel::write(&workbook, path)?;
            excel::fix_drawing_rids(path)?;
        } else {
            degraded = is_xlsx;
            rebuild(sheet, edits, settings, pictures, path)
                .map_err(|error| format!("另存工作簿失败：{error}"))?;
        }
        temp.persist(&output_path)
            .map_err(|error| format!("无法保存文件，请检查权限或关闭已打开的文件：{error}"))?;
    }
    progress(Progress {
        message: "已完成",
        current: total,
        total,
    });
    Ok(GenerateResult {
        total_rows: total,
        success: total - failed.len(),
        failed,
        output_path,
        degraded,
    })
}

fn dimensions(pictures: &[Picture]) -> (u32, u32) {
    let mut width = 84;
    let mut height = 20;
    for picture in pictures {
        width = width.max(u32::from_be_bytes(picture.bytes[16..20].try_into().unwrap()) + 10);
        height = height.max(u32::from_be_bytes(picture.bytes[20..24].try_into().unwrap()) + 5);
    }
    (width.min(1785), height.min(545))
}

fn rebuild(
    sheet: &SourceSheet,
    edits: &Edits,
    settings: &Settings,
    pictures: Vec<Picture>,
    path: &str,
) -> Result<(), XlsxError> {
    let mut book = Workbook::new();
    let page = book.add_worksheet();
    let name: String = sheet
        .name
        .replace(['[', ']', ':', '*', '?', '/', '\\'], "_")
        .chars()
        .take(31)
        .collect();
    let name = name.trim_matches('\'');
    if !name.is_empty() {
        page.set_name(name)?;
    }
    let center = Format::new()
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter);
    for (row, cells) in sheet.rows.iter().enumerate() {
        for column in 0..cells.len() {
            let text = grid::value(sheet, edits, (row, column));
            if text.is_empty() {
                continue;
            }
            if column + 1 == settings.data_column && settings.includes(row) {
                page.write_string_with_format(row as u32, column as u16, text, &center)?;
            } else {
                page.write_string(row as u32, column as u16, text)?;
            }
        }
    }
    let column = (settings.output_column - 1) as u16;
    let (width, height) = dimensions(&pictures);
    page.set_column_width_pixels(column, width)?;
    for picture in pictures {
        let row = picture.row as u32;
        page.set_row_height_pixels(row, height)?;
        page.insert_image_fit_to_cell_centered(
            row,
            column,
            &Image::new_from_buffer(&picture.bytes)?,
        )?;
    }
    let mut writer = BufWriter::with_capacity(128 * 1024, fs::File::create(path)?);
    book.save_to_writer(&mut writer)?;
    writer.flush()?;
    Ok(())
}

fn png_name(row: usize, value: &str) -> String {
    let clean: String = value
        .trim()
        .chars()
        .take(60)
        .map(|character| {
            if character.is_control() || "/\\:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    format!("{row:04}-{clean}.png")
}

pub fn excel_path(mut path: PathBuf, input: &str) -> Result<PathBuf, String> {
    match path.extension() {
        None => {
            path.set_extension("xlsx");
        }
        Some(extension) if extension.eq_ignore_ascii_case("xlsx") => (),
        Some(_) => return Err("输出只能是 .xlsx 文件".into()),
    }
    if path == Path::new(input)
        || path
            .canonicalize()
            .is_ok_and(|target| fs::canonicalize(input).is_ok_and(|source| target == source))
    {
        return Err("输出文件不能覆盖源文件，请换一个文件名".into());
    }
    Ok(path)
}
