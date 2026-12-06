use super::Error;
use crate::atomic;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

/// Prepend a new changelog section for `version` to `path`.
///
/// `version` is the final display string (e.g. `v1.2.3`) and already includes
/// any configured tag prefix. `template` is the section body; if empty a single
/// `- Unreleased` bullet is used. `context` carries the release date the heading stamps.
pub fn update(
    path: impl AsRef<Path>,
    version: &str,
    template: &str,
    context: &super::context::ReleaseContext,
) -> Result<(), Error> {
    update_with_options(path, version, template, false, None, context)
}

pub fn update_with_options(
    path: impl AsRef<Path>,
    version: &str,
    template: &str,
    full_template: bool,
    header_template: Option<&str>,
    context: &super::context::ReleaseContext,
) -> Result<(), Error> {
    let path = path.as_ref();
    let path_str = path.display().to_string();
    let content = fs::read_to_string(path).map_err(|e| Error::Read {
        path: path_str.clone(),
        source: e,
    })?;

    if let Some(updated) = compute_update(&content, version, template, full_template, header_template, context)? {
        atomic::write_atomic(path, updated).map_err(|e| Error::Write {
            path: path_str,
            source: e,
        })?;
    }
    Ok(())
}

/// Compute the updated changelog content in memory without performing disk I/O.
/// Returns `Ok(Some(new_content))` if an update is needed, or `Ok(None)` if
/// `version` is already present in `content`.
pub fn compute_update(
    content: &str,
    version: &str,
    template: &str,
    full_template: bool,
    header_template: Option<&str>,
    context: &super::context::ReleaseContext,
) -> Result<Option<String>, Error> {
    let version_tag = format!("[{version}]");
    if content
        .lines()
        .any(|line| line.starts_with("## [") && line.contains(&version_tag))
    {
        return Ok(None);
    }

    let is_full = full_template || template.trim_start().starts_with("## ") || template.trim_start().starts_with("# ");

    let section = if is_full {
        format_full_section(template)
    } else {
        let heading = render_heading(header_template, version, context)?;
        if template.is_empty() {
            format!("{heading}\n\n- Unreleased\n")
        } else {
            format!("{heading}\n\n{template}\n")
        }
    };

    Ok(Some(insert_section(content, &section)))
}

fn format_full_section(template: &str) -> String {
    if template.is_empty() {
        "- Unreleased\n".to_string()
    } else {
        let mut s = template.trim().to_string();
        s.push('\n');
        s
    }
}

fn render_heading(
    header_template: Option<&str>,
    version: &str,
    context: &super::context::ReleaseContext,
) -> Result<String, Error> {
    let Some(ht) = header_template else {
        // The date is the value the caller resolved (#288 S4). Re-reading the wall clock here is what
        // let the heading and the `{{date}}` body disagree once the two reads straddled midnight.
        if context.date.is_empty() {
            return Err(Error::MissingReleaseDate);
        }
        return Ok(format!("## [{version}] - {}", context.date));
    };

    super::render::render_template(ht, context)
}

fn detect_line_ending(content: &str) -> &'static str {
    if content.contains("\r\n") { "\r\n" } else { "\n" }
}

fn normalize_line_endings(text: &str, line_ending: &str) -> String {
    let mut normalized = text.replace("\r\n", "\n");
    if line_ending == "\r\n" {
        normalized = normalized.replace('\n', "\r\n");
    }
    normalized
}

fn insert_section(content: &str, section: &str) -> String {
    let line_ending = detect_line_ending(content);
    let normalized_section = normalize_line_endings(section, line_ending);
    let lines: Vec<&str> = content.lines().collect();
    let idx = find_insertion_index(&lines);

    let double_ending = format!("{line_ending}{line_ending}");
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if i == idx {
            if !out.is_empty() && !out.ends_with(&double_ending) {
                out.push_str(line_ending);
            }
            out.push_str(&normalized_section);
        }
        out.push_str(line);
        out.push_str(line_ending);
    }
    if idx == lines.len() {
        if !out.is_empty() && !out.ends_with(&double_ending) {
            out.push_str(line_ending);
        }
        out.push_str(&normalized_section);
    }
    out
}

fn find_insertion_index(lines: &[&str]) -> usize {
    if let Some(pos) = lines
        .iter()
        .position(|line| line.starts_with("## [") || line.starts_with("## "))
    {
        return pos;
    }

    if let Some(pos) = lines.iter().position(|line| line.starts_with("# Changelog")) {
        let mut i = pos + 1;
        while i < lines.len() && (lines[i].trim_start().starts_with("<!--") || lines[i].trim().is_empty()) {
            i += 1;
        }
        return i;
    }

    if !lines.is_empty() && lines[0].starts_with("# ") {
        let mut i = 1;
        while i < lines.len() && (lines[i].trim_start().starts_with("<!--") || lines[i].trim().is_empty()) {
            i += 1;
        }
        return i;
    }

    0
}

/// Format a `SystemTime` as `YYYY-MM-DD` in the local-time approximation used
/// by cutver (days since the Unix epoch converted to a civil Gregorian date).
pub fn format_date(t: SystemTime) -> String {
    let days = days_since_epoch(t);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn days_since_epoch(t: SystemTime) -> i64 {
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => (d.as_secs() / 86400) as i64,
        Err(e) => {
            let s = e.duration().as_secs() as i64;
            -((s + 86399) / 86400)
        }
    }
}

/// Convert days since 1970-01-01 to a proleptic Gregorian `(year, month, day)`.
/// Algorithm by Howard Hinnant, adapted to Rust integer arithmetic.
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z / 146_097 } else { (z - 146_096) / 146_097 };
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64 + era * 400) as i32;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u8, d as u8)
}

#[cfg(test)]
mod tests;
