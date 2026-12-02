//! Export des Dienstplans: schreibt die von der Oberfläche aufbereitete
//! Arbeitsmappe (Excel) bzw. das fertige PDF an einen Ort, den der Benutzer im
//! nativen Speicherdialog wählt. Kein Datenbankzugriff; der Zielpfad kommt nie
//! aus der Oberfläche.

use chrono::{Datelike, NaiveDate};
use rust_xlsxwriter::{
    Color, DocProperties, ExcelDateTime, Format, FormatAlign, FormatBorder, Workbook, Worksheet,
    XlsxError,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tauri::WebviewWindow;
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SheetCell {
    pub text: Option<String>,
    pub number: Option<f64>,
    pub date: Option<NaiveDate>,
    pub fill: Option<String>,
    pub color: Option<String>,
    pub bold: bool,
    pub size: Option<f64>,
    pub align: Option<String>,
    pub border: bool,
    pub wrap: bool,
    pub num_format: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SheetRow {
    pub height: Option<f64>,
    pub cells: Vec<SheetCell>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetSpec {
    pub name: String,
    pub landscape: bool,
    pub columns: Vec<f64>,
    pub rows: Vec<SheetRow>,
    pub freeze_rows: u32,
    pub freeze_cols: u16,
    pub repeat_rows: (u32, u32),
    pub footer: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkbookSpec {
    pub title: String,
    pub sheets: Vec<SheetSpec>,
}

/// `#rrggbb` → Farbe; alles andere bleibt ohne Farbe.
fn color(value: Option<&str>) -> Option<Color> {
    let hex = value?.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(Color::RGB)
}

fn cell_format(cell: &SheetCell) -> Format {
    let mut format = Format::new().set_align(FormatAlign::VerticalCenter);
    if let Some(fill) = color(cell.fill.as_deref()) {
        format = format.set_background_color(fill);
    }
    if let Some(font) = color(cell.color.as_deref()) {
        format = format.set_font_color(font);
    }
    if cell.bold {
        format = format.set_bold();
    }
    if let Some(size) = cell.size {
        format = format.set_font_size(size);
    }
    format = match cell.align.as_deref() {
        Some("left") => format.set_align(FormatAlign::Left),
        Some("center") => format.set_align(FormatAlign::Center),
        Some("right") => format.set_align(FormatAlign::Right),
        _ => format,
    };
    if cell.border {
        format = format
            .set_border(FormatBorder::Thin)
            .set_border_color(Color::RGB(0xCFC7BA));
    }
    if cell.wrap {
        format = format.set_text_wrap();
    }
    if let Some(num_format) = &cell.num_format {
        format = format.set_num_format(num_format);
    } else if cell.date.is_some() {
        format = format.set_num_format("dd.mm.yyyy");
    }
    format
}

fn write_cell(
    sheet: &mut Worksheet,
    row: u32,
    col: u16,
    cell: &SheetCell,
) -> Result<(), XlsxError> {
    let format = cell_format(cell);
    if let Some(number) = cell.number {
        sheet.write_number_with_format(row, col, number, &format)?;
    } else if let Some(date) = cell.date {
        let value =
            ExcelDateTime::from_ymd(date.year() as u16, date.month() as u8, date.day() as u8)?;
        sheet.write_datetime_with_format(row, col, &value, &format)?;
    } else if let Some(text) = cell.text.as_deref().filter(|text| !text.is_empty()) {
        // Immer als Text: Eingaben wie „=1+1“ werden nie zur Formel.
        sheet.write_string_with_format(row, col, text, &format)?;
    } else if cell.border || cell.fill.is_some() {
        sheet.write_blank(row, col, &format)?;
    }
    Ok(())
}

fn render(spec: &WorkbookSpec) -> Result<Vec<u8>, XlsxError> {
    let mut workbook = Workbook::new();
    workbook.set_properties(&DocProperties::new().set_title(&spec.title));
    for sheet_spec in &spec.sheets {
        let sheet = workbook.add_worksheet();
        sheet.set_name(&sheet_spec.name)?;
        for (col, width) in sheet_spec.columns.iter().enumerate() {
            sheet.set_column_width(col as u16, *width)?;
        }
        for (row, row_spec) in sheet_spec.rows.iter().enumerate() {
            let row = row as u32;
            if let Some(height) = row_spec.height {
                sheet.set_row_height(row, height)?;
            }
            for (col, cell) in row_spec.cells.iter().enumerate() {
                write_cell(sheet, row, col as u16, cell)?;
            }
        }
        sheet.set_freeze_panes(sheet_spec.freeze_rows, sheet_spec.freeze_cols)?;
        sheet.set_repeat_rows(sheet_spec.repeat_rows.0, sheet_spec.repeat_rows.1)?;
        sheet.set_paper_size(9); // A4
        if sheet_spec.landscape {
            sheet.set_landscape();
        }
        sheet.set_print_fit_to_pages(1, 0);
        sheet.set_print_center_horizontally(true);
        sheet.set_margins(0.4, 0.4, 0.5, 0.6, 0.3, 0.3);
        // „&“ leitet in Excel-Fußzeilen Steuercodes ein.
        let footer = sheet_spec.footer.replace('&', "&&");
        sheet.set_footer(format!("&L{footer}&RSeite &P von &N"));
    }
    workbook.save_to_buffer()
}

pub fn render_workbook(spec: &WorkbookSpec) -> Result<Vec<u8>, String> {
    render(spec).map_err(|error| format!("Excel-Datei konnte nicht erstellt werden: {error}"))
}

/// Vorgeschlagener Dateiname ohne Pfadanteile und unzulässige Zeichen.
pub fn safe_file_name(name: &str, extension: &str) -> String {
    let stem: String = name
        .strip_suffix(&format!(".{extension}"))
        .unwrap_or(name)
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let stem = stem.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let stem = if stem.is_empty() { "Dienstplan" } else { stem };
    format!("{stem}.{extension}")
}

/// Ergänzt eine fehlende Endung. Der Dialog hat das Überschreiben dann nur für
/// den Pfad ohne Endung bestätigt – eine vorhandene Datei bleibt unangetastet.
pub fn target_path(chosen: PathBuf, extension: &str) -> Result<PathBuf, String> {
    let has_extension = chosen
        .extension()
        .is_some_and(|current| current.eq_ignore_ascii_case(extension));
    if has_extension {
        return Ok(chosen);
    }
    let mut name = chosen.into_os_string();
    name.push(format!(".{extension}"));
    let target = PathBuf::from(name);
    if target.exists() {
        return Err(format!(
            "Die Datei existiert bereits: {}. Bitte einen anderen Namen wählen.",
            target.display()
        ));
    }
    Ok(target)
}

pub fn write_export(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| {
        format!(
            "Datei konnte nicht gespeichert werden ({}). Ist sie noch in einem anderen Programm geöffnet? {error}",
            path.display()
        )
    })
}

/// Speicherdialog und Schreiben; `None`, wenn der Benutzer abbricht.
fn save_with_dialog(
    window: &WebviewWindow,
    file_name: &str,
    label: &str,
    extension: &str,
    bytes: &[u8],
) -> Result<Option<String>, String> {
    let Some(chosen) = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title("Dienstplan exportieren")
        .set_file_name(safe_file_name(file_name, extension))
        .add_filter(label, &[extension])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let chosen = chosen
        .into_path()
        .map_err(|error| format!("Ungültiger Speicherort: {error}"))?;
    let path = target_path(chosen, extension)?;
    write_export(&path, bytes)?;
    Ok(Some(path.display().to_string()))
}

async fn blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| format!("Hintergrundaufgabe fehlgeschlagen: {error}"))?
}

#[tauri::command]
pub async fn save_schedule_xlsx_command(
    window: WebviewWindow,
    file_name: String,
    workbook: WorkbookSpec,
) -> Result<Option<String>, String> {
    blocking(move || {
        let bytes = render_workbook(&workbook)?;
        save_with_dialog(&window, &file_name, "Excel-Arbeitsmappe", "xlsx", &bytes)
    })
    .await
}

#[tauri::command]
pub async fn save_schedule_pdf_command(
    window: WebviewWindow,
    file_name: String,
    bytes: Vec<u8>,
) -> Result<Option<String>, String> {
    blocking(move || {
        if !bytes.starts_with(b"%PDF-") {
            return Err("Das erzeugte PDF ist ungültig.".to_string());
        }
        save_with_dialog(&window, &file_name, "PDF-Dokument", "pdf", &bytes)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    fn spec() -> WorkbookSpec {
        serde_json::from_value(serde_json::json!({
            "title": "Dienstplan Dezember 2026",
            "sheets": [{
                "name": "Dienstplan",
                "landscape": true,
                "columns": [22.0, 6.0, 10.0],
                "freezeRows": 1,
                "freezeCols": 1,
                "repeatRows": [0, 0],
                "footer": "Wach & Schutz",
                "rows": [
                    { "height": 24.0, "cells": [{ "text": "Mitarbeiter", "bold": true, "border": true }] },
                    { "cells": [
                        { "text": "Łukasz Müßig" },
                        { "text": "=1+1", "fill": "#f2c65f", "color": "#24211e", "align": "center" },
                        { "number": 7.5, "numFormat": "0.00" },
                        { "date": "2026-12-24" },
                        {}
                    ] }
                ]
            }]
        }))
        .unwrap()
    }

    fn part(bytes: &[u8], name: &str) -> String {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    #[test]
    fn workbook_contains_values_and_print_setup() {
        let bytes = render_workbook(&spec()).unwrap();
        let sheet = part(&bytes, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("<v>7.5</v>"));
        // 24.12.2026 als Excel-Seriennummer
        assert!(sheet.contains("<v>46380</v>"), "{sheet}");
        assert!(!sheet.contains("<f>"), "Texte werden nie zu Formeln");
        assert!(sheet.contains("orientation=\"landscape\""));
        assert!(sheet.contains("paperSize=\"9\""));
        assert!(sheet.contains("fitToHeight=\"0\""));
        assert!(sheet.contains("topLeftCell=\"B2\""), "Fixierung");
        assert!(sheet.contains("Wach &amp;&amp; Schutz"));
        let strings = part(&bytes, "xl/sharedStrings.xml");
        assert!(strings.contains("Łukasz Müßig"));
        assert!(strings.contains("=1+1"));
        assert!(part(&bytes, "xl/styles.xml").contains("FFF2C65F"));
        assert!(part(&bytes, "xl/workbook.xml").contains("_xlnm.Print_Titles"));
    }

    /// Rendert eine vom Frontend erzeugte Arbeitsmappe (Sichtprüfung):
    /// `EXPORT_SPEC=<json> EXPORT_OUT=<xlsx> cargo test render_spec_file -- --ignored`
    #[test]
    #[ignore]
    fn render_spec_file() {
        let json = std::fs::read_to_string(std::env::var("EXPORT_SPEC").unwrap()).unwrap();
        let spec: WorkbookSpec = serde_json::from_str(&json).unwrap();
        let bytes = render_workbook(&spec).unwrap();
        write_export(Path::new(&std::env::var("EXPORT_OUT").unwrap()), &bytes).unwrap();
    }

    #[test]
    fn invalid_colors_are_ignored() {
        for value in ["rot", "#12", "#zzzzzz", ""] {
            assert!(color(Some(value)).is_none());
        }
        assert!(color(None).is_none());
        assert!(color(Some("#a1B2c3")).is_some());
    }

    #[test]
    fn file_name_has_no_path_and_exactly_one_extension() {
        assert_eq!(
            safe_file_name("Dienstplan_2026-12.pdf", "pdf"),
            "Dienstplan_2026-12.pdf"
        );
        assert_eq!(safe_file_name("..\\a/b:c", "xlsx"), "_a_b_c.xlsx");
        assert_eq!(safe_file_name("  ", "pdf"), "Dienstplan.pdf");
    }

    #[test]
    fn missing_extension_is_added_but_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("dienstplan-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = target_path(dir.join("plan"), "pdf").unwrap();
        assert_eq!(target, dir.join("plan.pdf"));
        write_export(&target, b"%PDF-1").unwrap();
        assert!(target_path(dir.join("plan"), "pdf").is_err());
        // Ausdrücklich gewählte Datei (Überschreiben im Dialog bestätigt).
        assert_eq!(target_path(target.clone(), "pdf").unwrap(), target);
        // Unbeschreibbares Ziel ergibt einen verständlichen Fehler.
        let error = write_export(&dir, b"x").unwrap_err();
        assert!(error.contains("konnte nicht gespeichert werden"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
