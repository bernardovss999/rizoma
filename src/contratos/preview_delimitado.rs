//! Prévia de CSV e TSV. Espelha `packages/shared/src/delimitedPreview.ts`.
//!
//! O corte da célula conta unidades UTF-16, como `String.length` no T3, e não
//! parte um par de substitutos no meio.

const GENERIC: &[&str] = &[
    "application/octet-stream",
    "binary/octet-stream",
    "application/unknown",
    "video/mp2t",
    "video/vnd.dlna.mpeg-tts",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delimiter {
    Comma,
    Semicolon,
    Tab,
}

impl Delimiter {
    fn unit(self) -> u16 {
        match self {
            Self::Comma => b',' as u16,
            Self::Semicolon => b';' as u16,
            Self::Tab => b'\t' as u16,
        }
    }
}

pub struct PreviewLimits {
    pub max_rows: usize,
    pub max_columns: usize,
    pub max_cell_length: usize,
    pub detect_csv: bool,
}

impl Default for PreviewLimits {
    fn default() -> Self {
        Self { max_rows: 100, max_columns: 30, max_cell_length: 2000, detect_csv: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelimitedPreview {
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}

pub fn file_preview_delimiter(name: &str, mime_type: Option<&str>) -> Option<Delimiter> {
    let mime = mime_type
        .and_then(|mime| mime.split(';').next())
        .map(str::trim)
        .map(str::to_ascii_lowercase);
    if mime.as_deref() == Some("text/csv") {
        return Some(Delimiter::Comma);
    }
    if mime.as_deref() == Some("text/tab-separated-values") {
        return Some(Delimiter::Tab);
    }
    if let Some(mime) = mime.as_deref() {
        if mime != "text/plain" && !GENERIC.contains(&mime) {
            return None;
        }
    }
    if name.to_ascii_lowercase().ends_with(".csv") {
        Some(Delimiter::Comma)
    } else if name.to_ascii_lowercase().ends_with(".tsv") {
        Some(Delimiter::Tab)
    } else {
        None
    }
}

pub fn parse_delimited_preview(text: &str, mut delimiter: Delimiter, limits: PreviewLimits) -> DelimitedPreview {
    if delimiter == Delimiter::Comma && limits.detect_csv {
        delimiter = csv_preview_delimiter(text);
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let delim = delimiter.unit();
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell: Vec<u16> = Vec::new();
    let mut quoted = false;
    let mut truncated = false;
    let mut row_start = usize::from(units.first() == Some(&0xFEFF));
    let mut index = row_start;
    let end_cell = |cell: &mut Vec<u16>, row: &mut Vec<String>, truncated: &mut bool| {
        if cell.len() > limits.max_cell_length {
            let mut end = limits.max_cell_length;
            let before = cell.get(end.wrapping_sub(1)).copied().unwrap_or(0);
            let after = cell.get(end).copied().unwrap_or(0);
            if (0xD800..=0xDBFF).contains(&before) && (0xDC00..=0xDFFF).contains(&after) {
                end -= 1;
            }
            cell.truncate(end);
            *truncated = true;
        }
        if row.len() < limits.max_columns {
            row.push(String::from_utf16_lossy(cell));
        } else {
            *truncated = true;
        }
        cell.clear();
    };
    while index < units.len() {
        let unit = units[index];
        if unit == b'"' as u16 {
            if quoted && units.get(index + 1) == Some(&(b'"' as u16)) {
                if cell.len() <= limits.max_cell_length {
                    cell.push(unit);
                } else {
                    truncated = true;
                }
                index += 1;
                index += 1;
                continue;
            }
            if quoted || cell.is_empty() {
                quoted = !quoted;
                index += 1;
                continue;
            }
        }
        if !quoted && (unit == delim || unit == b'\n' as u16 || unit == b'\r' as u16) {
            end_cell(&mut cell, &mut row, &mut truncated);
            if unit != delim {
                rows.push(std::mem::take(&mut row));
                if unit == b'\r' as u16 && units.get(index + 1) == Some(&(b'\n' as u16)) {
                    index += 1;
                }
                row_start = index + 1;
                if rows.len() == limits.max_rows {
                    return DelimitedPreview { rows, truncated: truncated || index < units.len() - 1 };
                }
            }
        } else if cell.len() <= limits.max_cell_length {
            cell.push(unit);
        } else {
            truncated = true;
        }
        index += 1;
    }
    if row_start < units.len() {
        end_cell(&mut cell, &mut row, &mut truncated);
        rows.push(row);
    }
    DelimitedPreview { rows, truncated: truncated || quoted }
}

pub fn csv_preview_delimiter(text: &str) -> Delimiter {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut commas = [0u32, 0];
    let mut semicolons = [0u32, 0];
    let mut record = 0usize;
    let mut second = false;
    let mut quoted = false;
    let mut field_start = true;
    let mut index = usize::from(units.first() == Some(&0xFEFF));
    while index < units.len() {
        let unit = units[index];
        if quoted {
            if unit != b'"' as u16 {
                index += 1;
                continue;
            }
            if units.get(index + 1) == Some(&(b'"' as u16)) {
                index += 2;
                continue;
            }
            quoted = false;
        } else if unit == b'"' as u16 && field_start {
            quoted = true;
        } else if unit == b'\n' as u16 || unit == b'\r' as u16 {
            if record == 1 {
                break;
            }
            if unit == b'\r' as u16 && units.get(index + 1) == Some(&(b'\n' as u16)) {
                index += 1;
            }
            record = 1;
            field_start = true;
            index += 1;
            continue;
        } else if unit == b',' as u16 {
            commas[record] += 1;
        } else if unit == b';' as u16 {
            semicolons[record] += 1;
        }
        second |= record == 1;
        field_start = unit == b',' as u16 || unit == b';' as u16;
        index += 1;
    }
    if semicolons[0] <= commas[0] {
        return Delimiter::Comma;
    }
    if !second {
        return Delimiter::Semicolon;
    }
    let consistent_commas = commas[0] > 0 && commas[1] == commas[0];
    if semicolons[1] == semicolons[0] && !consistent_commas {
        Delimiter::Semicolon
    } else {
        Delimiter::Comma
    }
}
