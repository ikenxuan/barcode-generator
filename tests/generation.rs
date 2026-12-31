use bargen_lib::{barcode, excel, export::generate, grid::Edits, model::*, readers::read_source};
use rust_xlsxwriter::{Format, Workbook};
use std::{fs, path::Path};

fn workbook(path: &Path) {
    let mut book = Workbook::new();
    let page = book.add_worksheet();
    page.write_with_format(0, 0, "编号", &Format::new().set_bold())
        .unwrap();
    for row in 2..=10 {
        let value = if row == 6 {
            "中文数据".into()
        } else {
            format!("SKU-{row:04}")
        };
        page.write(row - 1, 0, value).unwrap();
    }
    book.add_worksheet().write(0, 0, "保留表").unwrap();
    book.save(path).unwrap();
}

fn options() -> Settings {
    Settings {
        start_row: 2,
        ..Settings::default()
    }
}

#[test]
fn excel_preserves_source_and_embeds_only_successful_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("工作簿.xlsx");
    workbook(&path);
    let before = fs::read(&path).unwrap();
    let source = read_source(path.to_str().unwrap()).unwrap();
    let edits = Edits::from([((1, 0), "000123".into())]);
    let result = generate(
        &source,
        0,
        &edits,
        &options(),
        Destination::Excel(dir.path().join("结果")),
        |_| {},
    )
    .unwrap();
    assert_eq!(
        (result.total_rows, result.success, result.failed.len()),
        (9, 8, 1)
    );
    assert_eq!(result.failed[0].row, 6);
    assert!(!result.degraded);
    assert_eq!(before, fs::read(&path).unwrap());
    let output = excel::open(result.output_path.to_str().unwrap()).unwrap();
    assert_eq!(output.sheet_count(), 2);
    let page = output.sheet(0).unwrap();
    assert_eq!(page.cell((1, 2)).unwrap().cell_value().value(), "000123");
    for row in 2..=10 {
        assert_eq!(page.image((2, row)).is_some(), row != 6);
    }
}

#[test]
fn png_names_counts_and_rendered_pixels_match_preview() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.xlsx");
    workbook(&path);
    let source = read_source(path.to_str().unwrap()).unwrap();
    let images = dir.path().join("images");
    let result = generate(
        &source,
        0,
        &Edits::new(),
        &options(),
        Destination::Png(images.clone()),
        |_| {},
    )
    .unwrap();
    assert_eq!(result.success, 8);
    assert_eq!(fs::read_dir(&images).unwrap().count(), 8);
    let actual = image::open(images.join("0002-SKU-0002.png"))
        .unwrap()
        .to_rgba8();
    assert_eq!(
        actual,
        barcode::render_image("SKU-0002", options().format, &options().style).unwrap()
    );
}

#[test]
fn csv_rebuild_preserves_text_and_skips_blanks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("[编号].csv");
    fs::write(&path, "编号,备注\n0012,=SUM(1)\n,空行\nSKU-A2,\n").unwrap();
    let source = read_source(path.to_str().unwrap()).unwrap();
    let result = generate(
        &source,
        0,
        &Edits::new(),
        &options(),
        Destination::Excel(dir.path().join("out.xlsx")),
        |_| {},
    )
    .unwrap();
    assert_eq!(result.success, 2);
    let output = excel::open(result.output_path.to_str().unwrap()).unwrap();
    let page = output.sheet(0).unwrap();
    assert_eq!(page.cell((1, 1)).unwrap().cell_value().value(), "编号");
    assert_eq!(page.cell((1, 2)).unwrap().cell_value().value(), "0012");
    assert_eq!(page.cell((2, 2)).unwrap().cell_value().value(), "=SUM(1)");
    assert!(page.image((2, 2)).is_some());
    assert!(page.image((2, 3)).is_none());
    assert!(page.image((2, 4)).is_some());
}

#[test]
fn prefixed_namespace_rebuild_cannot_overwrite_source() {
    use std::io::{Read, Write};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original.xlsx");
    workbook(&path);
    let mut original = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    let prefixed = dir.path().join("prefixed.xlsx");
    let mut archive = zip::ZipWriter::new(fs::File::create(&prefixed).unwrap());
    for index in 0..original.len() {
        let mut entry = original.by_index(index).unwrap();
        if entry.name() == "xl/workbook.xml" {
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            let text = text.replace("<workbook ", "<x:workbook xmlns:x=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" ")
                .replace("</workbook>", "</x:workbook>").replace("<sheet", "<x:sheet").replace("</sheets>", "</x:sheets>");
            archive
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            archive.write_all(text.as_bytes()).unwrap();
        } else {
            archive.raw_copy_file(entry).unwrap();
        }
    }
    archive.finish().unwrap();
    let source = read_source(prefixed.to_str().unwrap()).unwrap();
    let run = |output| {
        generate(
            &source,
            0,
            &Edits::new(),
            &options(),
            Destination::Excel(output),
            |_| {},
        )
    };
    assert!(
        run(prefixed.clone())
            .unwrap_err()
            .contains("不能覆盖源文件")
    );
    assert!(
        run(dir.path().join("bad.xlsx.txt"))
            .unwrap_err()
            .contains("只能是 .xlsx")
    );
    let result = run(dir.path().join("out.xlsx")).unwrap();
    assert!(result.degraded);
    assert_eq!(result.success, 8);
    let output = excel::open(result.output_path.to_str().unwrap()).unwrap();
    assert!(output.sheet(0).unwrap().image((2, 2)).is_some());
}

#[test]
fn formats_and_limits() {
    for (format, text) in BarcodeFormat::ALL.into_iter().zip([
        "AB12",
        "750103131130",
        "1234567",
        "036000291452",
        "abc-1",
        "123456",
        "15400141288764",
        "中文🌲",
    ]) {
        barcode::render_image(text, format, &BarcodeStyle::default()).unwrap();
    }
    for text in ["036000291453", "0A3600029145", "数字"] {
        assert!(barcode::encode(text, BarcodeFormat::Upca).is_err());
    }
    let invalid = BarcodeStyle {
        foreground: "中文".into(),
        ..BarcodeStyle::default()
    };
    assert!(invalid.validate().is_err());
    assert!(
        barcode::render_image(
            &"9".repeat(4096),
            BarcodeFormat::Code128,
            &BarcodeStyle::default()
        )
        .is_err()
    );
}
