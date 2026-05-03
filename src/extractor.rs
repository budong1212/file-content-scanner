//! Text extraction for all supported file types.

use anyhow::{Context, Result};
use std::{fs, path::Path};

pub fn extract_text(path: &Path) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "txt" | "csv" | "html" | "htm" => extract_text_file(path),
        "docx" => extract_docx(path),
        "doc" => extract_doc_fallback(path),
        "xlsx" | "xls" => extract_excel(path),
        "pptx" => extract_pptx(path),
        "ppt" => extract_ppt_fallback(path),
        "pdf" => extract_pdf(path),
        _ => Ok(String::new()),
    }
}

// ── Plain text / HTML ─────────────────────────────────────────────────────────

fn extract_text_file(path: &Path) -> Result<String> {
    let bytes = fs::read(path).with_context(|| format!("读取文件失败: {}", path.display()))?;
    // try UTF-8 first, then GBK/GB18030 fallback
    if let Ok(s) = std::str::from_utf8(&bytes) {
        return Ok(s.to_owned());
    }
    let (cow, _, _) = encoding_rs::GB18030.decode(&bytes);
    Ok(cow.into_owned())
}

// ── DOCX ──────────────────────────────────────────────────────────────────────

fn extract_docx(path: &Path) -> Result<String> {
    use std::io::Read;
    let file = fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut xml = String::new();
    // word/document.xml holds the main body text
    if let Ok(mut entry) = archive.by_name("word/document.xml") {
        entry.read_to_string(&mut xml)?;
    }
    Ok(strip_xml_tags(&xml))
}

fn extract_doc_fallback(path: &Path) -> Result<String> {
    // For legacy .doc we do a best-effort raw byte scan for printable ASCII/UTF-8 runs
    let bytes = fs::read(path)?;
    let text = bytes
        .windows(1)
        .filter(|b| b[0] >= 0x20 && b[0] < 0x7f)
        .map(|b| b[0] as char)
        .collect::<String>();
    Ok(text)
}

// ── Excel ─────────────────────────────────────────────────────────────────────

fn extract_excel(path: &Path) -> Result<String> {
    use calamine::{open_workbook_auto, Reader};
    let mut workbook = open_workbook_auto(path)
        .with_context(|| format!("打开 Excel 失败: {}", path.display()))?;
    let mut out = String::new();
    for name in workbook.sheet_names().to_owned() {
        if let Ok(range) = workbook.worksheet_range(&name) {
            for row in range.rows() {
                for cell in row {
                    out.push_str(&cell.to_string());
                    out.push(' ');
                }
                out.push('\n');
            }
        }
    }
    Ok(out)
}

// ── PPTX ──────────────────────────────────────────────────────────────────────

fn extract_pptx(path: &Path) -> Result<String> {
    use std::io::Read;
    let file = fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut out = String::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_owned();
        if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
            let mut xml = String::new();
            entry.read_to_string(&mut xml)?;
            out.push_str(&strip_xml_tags(&xml));
            out.push('\n');
        }
    }
    Ok(out)
}

fn extract_ppt_fallback(path: &Path) -> Result<String> {
    extract_doc_fallback(path) // same raw-byte approach
}

// ── PDF ───────────────────────────────────────────────────────────────────────

fn extract_pdf(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    let text = pdf_extract::extract_text_from_mem(&bytes)
        .unwrap_or_default();
    Ok(text)
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Remove XML tags, returning only text content.
fn strip_xml_tags(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len() / 2);
    let mut in_tag = false;
    for ch in xml.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}
