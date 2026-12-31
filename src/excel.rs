//! Excel I/O：umya-spreadsheet v3 读写现有 xlsx，保留原格式、支持插图。

use std::io::Read;
use umya_spreadsheet::reader;
use umya_spreadsheet::structs::Image;
use umya_spreadsheet::structs::drawing::spreadsheet::{EditAsValues, MarkerType, TwoCellAnchor};
use umya_spreadsheet::writer;

pub fn open(path: &str) -> Result<umya_spreadsheet::Workbook, String> {
    if !std::path::Path::new(path).exists() {
        return Err(format!("文件不存在: {path}"));
    }
    reader::xlsx::read(path).map_err(|e| format!("打开 Excel 失败: {e}"))
}

/// 把 PNG 嵌入到指定单元格（1-based 列行号），铺满整格。
pub fn embed_png(
    ws: &mut umya_spreadsheet::structs::Worksheet,
    col: u32,
    row: u32,
    png: &[u8],
    width_px: u32,
    height_px: u32,
) {
    // TwoCellAnchor：from = 输出单元格左上，to = 下一行同列右上。
    // 避免 OneCellAnchor 的 ext 尺寸在部分渲染器（WPS 等）下被错误放大。
    // 图片本体走 new_image_with_dimensions 的完整配置（拉伸/几何/非可视属性），
    // 手工组装会漏字段导致 Excel 报「已删除的部件: 绘图形状」。
    let mut from = MarkerType::default();
    from.set_coordinate(cell_coordinate(col, row));
    let mut to = MarkerType::default();
    to.set_coordinate(cell_coordinate(col + 1, row + 1));

    let mut staged = Image::default();
    staged.new_image_with_dimensions(
        height_px,
        width_px,
        &format!("barcode-{col}-{row}.png"),
        png.to_vec(),
        from.clone(),
    );
    let mut picture = staged
        .one_cell_anchor()
        .and_then(|a| a.picture())
        .cloned()
        .expect("staged picture must exist");
    // cNvPr id 需全局唯一，否则 Excel 可能提示修复
    picture
        .non_visual_picture_properties_mut()
        .non_visual_drawing_properties_mut()
        .set_id((row << 8) | col);

    let mut anchor = TwoCellAnchor::default();
    anchor.set_from_marker(from);
    anchor.set_to_marker(to);
    anchor.set_edit_as(EditAsValues::OneCell);
    anchor.set_picture(picture);

    let mut image = Image::default();
    image.set_two_cell_anchor(anchor);
    ws.add_image(image);
}

fn cell_coordinate(col: u32, row: u32) -> String {
    format!("{}{row}", column_letter(col))
}

/// 1-based 列号转 Excel 列字母（1 -> A, 27 -> AA）。
pub fn column_letter(mut col: u32) -> String {
    let mut out = Vec::new();
    while col > 0 {
        let rem = ((col - 1) % 26) as u8;
        out.push(b'A' + rem);
        col = (col - 1) / 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

pub fn write(book: &umya_spreadsheet::Workbook, path: &str) -> Result<(), String> {
    writer::xlsx::write(book, path).map_err(|e| format!("保存 Excel 失败: {e}"))
}

/// 修复 umya 的 rId 错位 bug：当 pageSetup 有打印参数（paperSize 等）但无
/// 打印机对象时，worksheet XML 里 drawing 占用 rId2，而 rels 文件只分配了
/// rId1 —— Excel 会报「已删除的部件: 绘图形状」。此函数把 rels 里 drawing
/// 关系的 Id 对齐到 XML 实际引用的值。
pub fn fix_drawing_rids(path: &str) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;

    // 收集 (sheet xml 名, rels 名) 对
    let mut pairs: Vec<(String, String)> = Vec::new();
    for name in zip.file_names() {
        if name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml") {
            let base = name.rsplit('/').next().unwrap_or_default();
            pairs.push((name.to_owned(), format!("xl/worksheets/_rels/{base}.rels")));
        }
    }

    let mut fixes: Vec<(String, String)> = Vec::new();
    for (xml_name, rels_name) in &pairs {
        let xml = match zip.by_name(xml_name) {
            Ok(f) => String::from_utf8_lossy(&read_entry(f)).into_owned(),
            Err(_) => continue,
        };
        let Some(referenced) = extract_drawing_rid(&xml) else {
            continue;
        };
        let rels = match zip.by_name(rels_name) {
            Ok(f) => String::from_utf8_lossy(&read_entry(f)).into_owned(),
            Err(_) => continue,
        };
        match extract_drawing_rel_id(&rels) {
            Some(current) if current != referenced => {
                fixes.push((rels_name.clone(), rels.replace(
                    &format!("Id=\"{current}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing\""),
                    &format!("Id=\"{referenced}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing\""),
                )));
            }
            _ => {}
        }
    }
    drop(zip);

    if fixes.is_empty() {
        return Ok(());
    }
    rewrite_zip_entries(path, &fixes)
}

fn read_entry(mut f: zip::read::ZipFile) -> Vec<u8> {
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok();
    buf
}

fn extract_drawing_rid(xml: &str) -> Option<String> {
    const TAG: &str = "<drawing r:id=\"";
    let idx = xml.find(TAG)?;
    let rest = &xml[idx + TAG.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_drawing_rel_id(rels: &str) -> Option<String> {
    const TYPE_MARK: &str = "relationships/drawing";
    let idx = rels.find(TYPE_MARK)?;
    let before = &rels[..idx];
    const ID_MARK: &str = "Id=\"";
    let start = before.rfind(ID_MARK)? + ID_MARK.len();
    let end = before[start..].find('"')? + start;
    Some(before[start..end].to_string())
}

/// 重建 zip：替换指定 entry 内容
fn rewrite_zip_entries(path: &str, fixes: &[(String, String)]) -> Result<(), String> {
    let src = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let parent = std::path::Path::new(path)
        .parent()
        .unwrap_or(std::path::Path::new("."));
    let dst = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    let mut ar = zip::ZipArchive::new(src).map_err(|e| e.to_string())?;
    let mut zw = zip::ZipWriter::new(dst);
    for i in 0..ar.len() {
        let entry = ar.by_index(i).map_err(|error| error.to_string())?;
        let name = entry.name().to_string();
        let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let replaced = fixes.iter().find(|(n, _)| *n == name);
        if let Some((_, data)) = replaced {
            zw.start_file(name, opts).map_err(|e| e.to_string())?;
            std::io::Write::write_all(&mut zw, data.as_bytes()).map_err(|e| e.to_string())?;
        } else {
            zw.raw_copy_file(entry).map_err(|error| error.to_string())?;
        }
    }
    drop(ar);
    zw.finish()
        .map_err(|error| error.to_string())?
        .persist(path)
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_letters() {
        assert_eq!(column_letter(1), "A");
        assert_eq!(column_letter(26), "Z");
        assert_eq!(column_letter(27), "AA");
        assert_eq!(column_letter(52), "AZ");
    }
}
