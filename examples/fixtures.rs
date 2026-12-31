use rust_xlsxwriter::{Format, Workbook};
use std::{error::Error, fs, io::Write, path::Path, process::Command};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

type Result = std::result::Result<(), Box<dyn Error>>;

fn fixtures(root: &Path) -> Result {
    fs::create_dir_all(root)?;
    let mut book = Workbook::new();
    let heading = Format::new().set_bold();
    for name in ["商品目录", "备用仓库"] {
        let sheet = book.add_worksheet().set_name(name)?;
        sheet.write_with_format(0, 0, "商品编码", &heading)?;
        sheet.write(0, 1, "条形码")?.write(0, 2, "批次")?;
        for row in 1..=2_000 {
            sheet.write(row, 0, format!("SKU-{row:07}"))?;
            sheet.write(row, 2, row % 37)?;
        }
    }
    book.save(root.join("catalog.xlsx"))?;

    for (name, count) in [("orders.csv", 10_000), ("warehouse.csv", 100_000)] {
        let mut writer = csv::Writer::from_path(root.join(name))?;
        writer.write_record(["商品编码", "条码", "规格", "库位", "单价", "库存"])?;
        for row in 1..=count {
            writer.serialize((
                format!("{row:016}"),
                "",
                "白色, S",
                row % 51,
                19.99,
                row % 329,
            ))?;
        }
        writer.flush()?;
    }
    let mixed = "SKU-0001,\"A,B\"\r\n,缺货\r\n雪梨,箱\r\n000001\r\nZ,\"换\n行\",加急\r\n";
    fs::write(
        root.join("mixed.csv"),
        format!("\u{feff}编号,备注\r\n{}", mixed.repeat(100)),
    )?;

    let mut archive = ZipWriter::new(fs::File::create(root.join("stock.ods"))?);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    archive.start_file("mimetype", stored)?;
    write!(archive, "application/vnd.oasis.opendocument.spreadsheet")?;
    archive.start_file("META-INF/manifest.xml", SimpleFileOptions::default())?;
    write!(
        archive,
        r#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>"#
    )?;
    archive.start_file("content.xml", SimpleFileOptions::default())?;
    write!(
        archive,
        r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.2"><office:body><office:spreadsheet><table:table table:name="库存">"#
    )?;
    for row in 0..=512 {
        let code = if row == 0 {
            "批号".to_owned()
        } else {
            format!("LOT-{row:06}")
        };
        write!(
            archive,
            r#"<table:table-row><table:table-cell office:value-type="string"><text:p>{code}</text:p></table:table-cell></table:table-row>"#
        )?;
    }
    write!(
        archive,
        "</table:table></office:spreadsheet></office:body></office:document-content>"
    )?;
    archive.finish()?;
    Ok(())
}

fn main() -> Result {
    let root = Path::new("target/bench-data");
    let mut binaries: Vec<_> = std::env::args_os().skip(1).collect();
    if binaries.is_empty() {
        return fixtures(root);
    }
    if binaries.len() > 2 {
        return Err("用法: fixtures [新版 perf 路径] [旧版 perf 路径]".into());
    }
    for round in 0..=3 {
        println!("round {round}");
        for (file, limit, png) in [
            ("catalog.xlsx", "2000", false),
            ("orders.csv", "1000", false),
            ("stock.ods", "512", false),
            ("mixed.csv", "500", false),
            ("warehouse.csv", "1000", true),
        ] {
            for binary in &binaries {
                let mut command = Command::new(binary);
                command.arg(root.join(file)).arg(limit);
                if png {
                    command.arg("--png");
                }
                if !command.status()?.success() {
                    return Err(format!("{binary:?} {file}: benchmark failed").into());
                }
            }
        }
        binaries.reverse();
    }
    Ok(())
}
