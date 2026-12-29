//! Vault templates: discovery, `{{variable}}` expansion, insertion into the
//! active note, and creating new notes pre-filled from a template.
//!
//! Markdown files stay the source of truth — templates are ordinary `.md`
//! files living in the configured template folder and are only ever written
//! when the user explicitly asks for it (creating a template, or loading the
//! bundled starter set).

use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dioxus::prelude::*;
use orynthia_core::{DocumentKind, VaultManager};

use super::persistence::current_utc_ymd;
use super::workspace::WorkspaceState;

/// Maximum directory depth descended while scanning for templates.
const MAX_TEMPLATE_DEPTH: usize = 8;

/// Starter templates embedded in the binary. They are offered through the
/// template picker's empty state and never written unless the user asks.
const STARTER_TEMPLATES: &[(&str, &str)] = &[
    (
        "daily-notes",
        include_str!("../../assets/Templates/daily-notes.md"),
    ),
    (
        "learning-log",
        include_str!("../../assets/Templates/learning-log.md"),
    ),
    (
        "meeting-notes",
        include_str!("../../assets/Templates/meeting-notes.md"),
    ),
    (
        "note-template",
        include_str!("../../assets/Templates/note-template.md"),
    ),
    (
        "project-plan",
        include_str!("../../assets/Templates/project-plan.md"),
    ),
];

const MONTHS_FULL: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTHS_ABBR: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const WEEKDAYS_FULL: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const WEEKDAYS_ABBR: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// Format tokens recognised after `{{date:...}}` / `{{time:...}}` /
/// `{{datetime:...}}`. Ordered longest-first so `MMMM` wins over `MMM` and
/// `MM`, and `dddd` over `ddd`.
///
/// Both moment.js (`dddd`, `ddd`, `D`, `M`) and Unicode date patterns
/// (`EEEE`, `EEE`, `DD`, `MM`) spellings are accepted.
const FORMAT_TOKENS: &[&str] = &[
    "dddd", "EEEE", "ddd", "EEE", "YYYY", "MMMM", "MMM", "YY", "MM", "DD", "HH", "mm", "ss", "M",
    "D", "m", "s",
];

/// A Markdown template discovered inside the vault's template folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateEntry {
    /// Human readable name (file stem).
    pub name: String,
    /// Vault-relative path of the template file.
    pub rel_path: PathBuf,
    /// Path relative to the template folder without the extension, using `/`
    /// separators (e.g. `daily-notes`, `meetings/standup`).
    pub label: String,
}

/// Where the template picker should apply the chosen template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplateMode {
    /// Append the expanded template to the active note.
    #[default]
    Insert,
    /// Create a brand new note seeded from the template.
    NewNote,
}

/// UTC wall clock used while expanding a template.
///
/// Orynthia carries no date dependency, so templates use UTC to stay
/// consistent with `{{date}}` and the daily-note file name helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateClock {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl TemplateClock {
    pub fn now_utc() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let (year, month, day) = current_utc_ymd();
        let sod = secs.rem_euclid(86_400) as u32;
        Self {
            year,
            month,
            day,
            hour: sod / 3600,
            minute: (sod % 3600) / 60,
            second: sod % 60,
        }
    }

    pub fn date(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn time(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    pub fn datetime(self) -> String {
        format!("{} {}", self.date(), self.time())
    }

    /// `0 = Sunday .. 6 = Saturday`, derived from days since 1970-01-01.
    pub fn weekday(self) -> u32 {
        let days = days_from_civil(self.year, self.month, self.day);
        (((days % 7) + 7 + 4) % 7) as u32
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Values substituted into `{{variable}}` placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateContext {
    pub title: String,
    pub clock: TemplateClock,
}

impl TemplateContext {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            clock: TemplateClock::now_utc(),
        }
    }

    /// Build a context from an explicit clock (deterministic in tests).
    #[allow(dead_code)]
    pub fn with_clock(title: impl Into<String>, clock: TemplateClock) -> Self {
        Self {
            title: title.into(),
            clock,
        }
    }
}

/// Render `{{variable}}` / `{{variable:format}}` placeholders.
///
/// Returns the expanded text plus, when the template contained `{{cursor}}`,
/// the byte offset at which the caret should be placed. Unknown placeholders
/// are preserved verbatim so template authors can ship their own tokens.
pub fn expand_template(raw: &str, ctx: &TemplateContext) -> (String, Option<usize>) {
    let mut out = String::with_capacity(raw.len());
    let mut caret = None;
    let mut rest = raw;

    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            // Unbalanced placeholder: emit the remainder untouched.
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let inner = &after[..end];
        let (name, format) = match inner.split_once(':') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };

        if name.eq_ignore_ascii_case("cursor") {
            caret = Some(out.len());
        } else {
            match resolve_token(name, format, ctx) {
                Some(value) => out.push_str(&value),
                None => {
                    out.push_str("{{");
                    out.push_str(inner);
                    out.push_str("}}");
                }
            }
        }
        rest = &after[end + 2..];
    }

    out.push_str(rest);
    (out, caret)
}

/// Resolve a single placeholder name to its rendered value.
fn resolve_token(name: &str, format: Option<&str>, ctx: &TemplateContext) -> Option<String> {
    let clock = ctx.clock;
    if name.eq_ignore_ascii_case("title") {
        return Some(ctx.title.clone());
    }
    if name.eq_ignore_ascii_case("date") {
        return Some(match format {
            Some(fmt) => render_format(fmt, clock),
            None => clock.date(),
        });
    }
    if name.eq_ignore_ascii_case("time") {
        return Some(match format {
            Some(fmt) => render_format(fmt, clock),
            None => clock.time(),
        });
    }
    if name.eq_ignore_ascii_case("datetime") || name.eq_ignore_ascii_case("now") {
        return Some(match format {
            Some(fmt) => render_format(fmt, clock),
            None => clock.datetime(),
        });
    }
    None
}

/// Expand date/time tokens: `YYYY` / `YY` / `MMMM` / `MMM` / `MM` / `M` /
/// `DD` / `D` / `HH` / `mm` / `m` / `ss` / `s` plus weekday names (`dddd` /
/// `ddd`, or the Unicode `EEEE` / `EEE` spellings). Every other character
/// passes through untouched.
fn render_format(fmt: &str, clock: TemplateClock) -> String {
    let mut out = String::with_capacity(fmt.len() + 8);
    let mut rest = fmt;
    while !rest.is_empty() {
        let token = FORMAT_TOKENS.iter().find(|t| rest.starts_with(*t));
        match token {
            Some(tok) => {
                out.push_str(&token_value(tok, clock));
                rest = &rest[tok.len()..];
            }
            None => {
                let ch = rest.chars().next().unwrap_or('\u{fffd}');
                out.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
    out
}

fn token_value(token: &str, clock: TemplateClock) -> String {
    let month_idx = clock.month.saturating_sub(1).min(11) as usize;
    let day_idx = clock.weekday().min(6) as usize;
    match token {
        "EEEE" | "dddd" => WEEKDAYS_FULL[day_idx].to_string(),
        "EEE" | "ddd" => WEEKDAYS_ABBR[day_idx].to_string(),
        "YYYY" => format!("{:04}", clock.year),
        "YY" => format!("{:02}", clock.year.rem_euclid(100)),
        "MMMM" => MONTHS_FULL[month_idx].to_string(),
        "MMM" => MONTHS_ABBR[month_idx].to_string(),
        "MM" => format!("{:02}", clock.month),
        "M" => clock.month.to_string(),
        "DD" => format!("{:02}", clock.day),
        "D" => clock.day.to_string(),
        "HH" => format!("{:02}", clock.hour),
        "mm" => format!("{:02}", clock.minute),
        "m" => clock.minute.to_string(),
        "ss" => format!("{:02}", clock.second),
        "s" => clock.second.to_string(),
        _ => token.to_string(),
    }
}

/// Join a vault-relative path onto the vault root, refusing anything that
/// could escape the vault (absolute paths, `..`, prefixes).
fn safe_join(root: &Path, rel: &Path) -> Option<PathBuf> {
    if rel.is_absolute() {
        return None;
    }
    if rel.components().any(|c| {
        matches!(
            c,
            Component::RootDir | Component::Prefix(_) | Component::ParentDir
        )
    }) {
        return None;
    }
    Some(root.join(rel))
}

/// True when a configured folder name stays inside the vault.
fn is_safe_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && !path.is_absolute()
        && path.components().all(|c| matches!(c, Component::Normal(_)))
}

/// Strip characters that are illegal in file names across platforms.
fn sanitize_template_name(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.trim().chars() {
        if matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            continue;
        }
        cleaned.push(ch);
    }
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        return "Untitled Template".to_string();
    }
    trimmed.chars().take(120).collect()
}

fn collect_templates(
    dir: &Path,
    rel_prefix: &Path,
    base_rel: &Path,
    out: &mut Vec<TemplateEntry>,
    depth: usize,
) {
    if depth > MAX_TEMPLATE_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_templates(
                &path,
                &rel_prefix.join(entry.file_name()),
                base_rel,
                out,
                depth + 1,
            );
            continue;
        }
        let is_markdown = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if !is_markdown {
            continue;
        }
        let rel_path = rel_prefix.join(entry.file_name());
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Template")
            .to_string();
        let label = rel_path
            .strip_prefix(base_rel)
            .unwrap_or(&rel_path)
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/");
        out.push(TemplateEntry {
            name,
            rel_path,
            label,
        });
    }
}

/// Move the caret of the note editor to a UTF-16 offset.
fn focus_note_caret(offset: usize) {
    let _ = dioxus::document::eval(&format!(
        "requestAnimationFrame(()=>requestAnimationFrame(()=>{{\
         const ta=document.querySelector('[data-note-editor]');\
         if(ta){{ta.focus();ta.setSelectionRange({offset},{offset});}}}}));"
    ));
}

impl WorkspaceState {
    /// Vault root plus the vault-relative template folder.
    fn templates_location(&self) -> Option<(PathBuf, PathBuf)> {
        let info = (self.vault)();
        let info = info?;
        let raw = (self.templates_folder)().trim().to_string();
        let candidate = if raw.is_empty() {
            PathBuf::from("Templates")
        } else {
            PathBuf::from(raw)
        };
        let rel = if is_safe_relative(&candidate) {
            candidate
        } else {
            PathBuf::from("Templates")
        };
        Some((info.root_path, rel))
    }

    /// Every `.md` template in the configured folder, including sub-folders.
    pub fn list_templates(&self) -> Vec<TemplateEntry> {
        let Some((root, rel)) = self.templates_location() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        collect_templates(&root.join(&rel), &rel, &rel, &mut out, 0);
        out.sort_by(|a, b| {
            a.label
                .to_lowercase()
                .cmp(&b.label.to_lowercase())
                .then_with(|| a.rel_path.cmp(&b.rel_path))
        });
        out
    }

    /// Number of templates available, for compact menu badges.
    pub fn template_count(&self) -> usize {
        self.list_templates().len()
    }

    /// Templates matching the template picker's current search query.
    pub fn filtered_templates(&self) -> Vec<TemplateEntry> {
        let query = (self.template_picker_query)().trim().to_lowercase();
        let all = self.list_templates();
        if query.is_empty() {
            return all;
        }
        all.into_iter()
            .filter(|t| {
                t.label.to_lowercase().contains(&query) || t.name.to_lowercase().contains(&query)
            })
            .collect()
    }

    /// Open the template picker in `mode`, clearing any previous query.
    pub fn open_template_picker(&self, mode: TemplateMode) {
        let mut open = self.template_picker_open;
        let mut selected_mode = self.template_picker_mode;
        let mut query = self.template_picker_query;
        selected_mode.set(mode);
        query.set(String::new());
        open.set(true);
    }

    /// Close the template picker and forget its search query.
    pub fn close_template_picker(&self) {
        let mut open = self.template_picker_open;
        let mut query = self.template_picker_query;
        open.set(false);
        query.set(String::new());
    }

    /// Read a template's raw Markdown, refusing paths outside the vault.
    pub fn read_template(&self, rel: &Path) -> Option<String> {
        let (root, _) = self.templates_location()?;
        let full = safe_join(&root, rel)?;
        std::fs::read_to_string(full).ok()
    }

    /// Insert a template at the end of the active note, expanding its
    /// placeholders and honouring an explicit `{{cursor}}` marker.
    pub fn insert_template(&mut self, template_rel: &Path) {
        if (self.active_note_path)().is_none() {
            self.notify("Open a note first");
            return;
        }
        if !(self.active_doc_editable)() {
            self.notify("Active document is read-only");
            return;
        }
        let Some(raw) = self.read_template(template_rel) else {
            self.notify("Could not read template file");
            return;
        };

        let title = (self.active_note_path)()
            .and_then(|p| {
                p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "Untitled".to_string());
        let (expanded, caret) = expand_template(&raw, &TemplateContext::new(title));

        self.push_note_undo();
        let mut content = (self.active_note_content)();
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        let prefix_len = content.len();
        content.push_str(&expanded);
        let caret_utf16 = caret.map(|byte| {
            content
                .get(..prefix_len + byte)
                .map(|s| s.encode_utf16().count())
                .unwrap_or_else(|| content.encode_utf16().count())
        });

        self.active_note_content.set(content);
        self.is_dirty.set(true);
        if let Some(offset) = caret_utf16 {
            focus_note_caret(offset);
        }
        self.notify("Template inserted");
    }

    /// Create a new Markdown note pre-filled with an expanded template.
    pub fn create_note_from_template(
        &mut self,
        title: String,
        template_rel: Option<&Path>,
    ) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };

        let raw = match template_rel {
            Some(rel) => match self.read_template(rel) {
                Some(raw) => raw,
                None => {
                    self.notify("Could not read template file");
                    return false;
                }
            },
            None => String::new(),
        };
        let trimmed_title = title.trim();
        let display_title = trimmed_title.strip_suffix(".md").unwrap_or(trimmed_title);
        let body = if template_rel.is_some() {
            Some(expand_template(&raw, &TemplateContext::new(display_title)).0)
        } else {
            None
        };

        match VaultManager::create_note(&info.root_path, None, &title) {
            Ok(rel_path) => {
                if let Some(body) = body {
                    if let Err(err) = std::fs::write(info.root_path.join(&rel_path), &body) {
                        self.notify(format!("Note created, but the template failed: {err}"));
                    }
                }
                if let Some(database) = (self.db)() {
                    if let Ok(content) = VaultManager::read_note(&info.root_path, &rel_path) {
                        let _ =
                            database.index_document(&rel_path, DocumentKind::Markdown, &content);
                    }
                }
                self.refresh_tree();
                self.open_note(rel_path);
                true
            }
            Err(err) => {
                self.notify(format!("Could not create note: {err}"));
                false
            }
        }
    }

    /// Create an empty template file and open it for editing.
    ///
    /// Returns the vault-relative path of the new template.
    pub fn create_template(&mut self, name: &str) -> Option<PathBuf> {
        let Some((root, rel)) = self.templates_location() else {
            self.notify("Open a vault first");
            return None;
        };
        let dir = root.join(&rel);
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.notify(format!("Could not create template folder: {err}"));
            return None;
        }

        let cleaned = sanitize_template_name(name);
        let mut file_name = format!("{cleaned}.md");
        let mut attempt = 1;
        while dir.join(&file_name).exists() {
            if attempt > 999 {
                self.notify("Too many templates share that name");
                return None;
            }
            file_name = format!("{cleaned} {attempt}.md");
            attempt += 1;
        }

        let mut body = String::new();
        body.push_str("# ");
        body.push_str(&cleaned);
        body.push_str("\n\n**Created:** {{date}}\n\n## Summary\n\n\n## Notes\n\n");

        let rel_path = rel.join(&file_name);
        if let Err(err) = std::fs::write(dir.join(&file_name), body) {
            self.notify(format!("Could not write template: {err}"));
            return None;
        }
        self.refresh_tree();
        self.notify(format!("Created template {cleaned}"));
        Some(rel_path)
    }

    /// Write the bundled starter templates into the template folder.
    ///
    /// Existing files are never overwritten. Returns how many were added.
    pub fn seed_default_templates(&mut self) -> usize {
        let Some((root, rel)) = self.templates_location() else {
            self.notify("Open a vault first");
            return 0;
        };
        let dir = root.join(&rel);
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.notify(format!("Could not create template folder: {err}"));
            return 0;
        }

        let mut added = 0usize;
        for (name, body) in STARTER_TEMPLATES {
            let path = dir.join(format!("{name}.md"));
            if path.exists() {
                continue;
            }
            if std::fs::write(path, body).is_ok() {
                added += 1;
            }
        }

        if added > 0 {
            self.refresh_tree();
            self.notify(format!("Added {added} starter template(s)"));
        } else {
            self.notify("Starter templates are already in your vault");
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: TemplateClock = TemplateClock {
        year: 2026,
        month: 12,
        day: 28,
        hour: 9,
        minute: 5,
        second: 7,
    };

    fn ctx(title: &str) -> TemplateContext {
        TemplateContext::with_clock(title, CLOCK)
    }

    #[test]
    fn expands_title_date_and_time() {
        let (out, caret) = expand_template("# {{title}}\n\n{{date}} {{time}}", &ctx("Rust"));
        assert_eq!(out, "# Rust\n\n2026-12-28 09:05");
        assert_eq!(caret, None);
    }

    #[test]
    fn expands_datetime_alias() {
        let (out, _) = expand_template("{{datetime}}", &ctx("n"));
        assert_eq!(out, "2026-12-28 09:05");
        let (out, _) = expand_template("{{now}}", &ctx("n"));
        assert_eq!(out, "2026-12-28 09:05");
    }

    #[test]
    fn expands_format_tokens() {
        let cases = [
            ("{{date:YYYY/MM/DD}}", "2026/12/28"),
            ("{{date:MMM D, YYYY}}", "Dec 28, 2026"),
            ("{{date:MMMM YYYY}}", "December 2026"),
            ("{{date:YY}}", "26"),
            ("{{date:EEEE}}", "Monday"),
            ("{{date:EEE}}", "Mon"),
            ("{{date:dddd, MMM D}}", "Monday, Dec 28"),
            ("{{date:M/D/YY}}", "12/28/26"),
            ("{{date:MMMM D, YYYY}}", "December 28, 2026"),
            ("{{time:HH:mm:ss}}", "09:05:07"),
            ("{{time:h:m:s}}", "h:5:7"),
            ("{{datetime:YYYY-MM-DD HH:mm}}", "2026-12-28 09:05"),
        ];
        for (input, expected) in cases {
            let (out, _) = expand_template(input, &ctx("n"));
            assert_eq!(out, expected, "input {input}");
        }
    }

    #[test]
    fn weekday_matches_known_dates() {
        // 1970-01-01 was a Thursday, 2026-12-28 is a Monday.
        let epoch = TemplateClock {
            year: 1970,
            month: 1,
            day: 1,
            ..CLOCK
        };
        assert_eq!(epoch.weekday(), 4);
        assert_eq!(CLOCK.weekday(), 1);
    }

    #[test]
    fn unknown_placeholders_are_preserved() {
        let (out, _) = expand_template("keep {{custom}} and {{title}}", &ctx("Rust"));
        assert_eq!(out, "keep {{custom}} and Rust");
    }

    #[test]
    fn cursor_marker_is_removed_and_reported() {
        let (out, caret) = expand_template("{{title}}\n\n{{cursor}}\nTail", &ctx("Note"));
        assert_eq!(out, "Note\n\n\nTail");
        assert_eq!(caret, Some("Note\n\n".len()));
        assert!(!out.contains("{{cursor}}"));
    }

    #[test]
    fn unbalanced_placeholder_is_left_intact() {
        let (out, caret) = expand_template("a {{title b", &ctx("x"));
        assert_eq!(out, "a {{title b");
        assert_eq!(caret, None);
    }

    #[test]
    fn case_insensitive_placeholder_names() {
        let (out, _) = expand_template("{{TITLE}} / {{Date}}", &ctx("N"));
        assert_eq!(out, "N / 2026-12-28");
    }

    #[test]
    fn starter_templates_expand_without_leftover_placeholders() {
        for (name, body) in STARTER_TEMPLATES {
            let (out, _) = expand_template(body, &ctx("Sample"));
            assert!(!out.contains("{{"), "{name} left an unexpanded placeholder");
            if body.contains("{{title}}") {
                assert!(out.contains("Sample"), "{name} did not expand {{title}}");
            }
            if body.contains("{{date}}") {
                assert!(out.contains("2026-12-28"), "{name} did not expand {{date}}");
            }
        }
    }

    #[test]
    fn safe_join_rejects_escapes() {
        let root = Path::new("/vault");
        assert_eq!(
            safe_join(root, Path::new("Templates/a.md")),
            Some(PathBuf::from("/vault/Templates/a.md"))
        );
        assert_eq!(safe_join(root, Path::new("../secrets.md")), None);
        assert_eq!(safe_join(root, Path::new("/etc/passwd")), None);
        assert_eq!(safe_join(root, Path::new("a/../../b.md")), None);
    }

    #[test]
    fn safe_relative_rejects_unsafe_folder_settings() {
        assert!(is_safe_relative(Path::new("Templates")));
        assert!(is_safe_relative(Path::new("Meta/Templates")));
        assert!(!is_safe_relative(Path::new("")));
        assert!(!is_safe_relative(Path::new("../Templates")));
        assert!(!is_safe_relative(Path::new("/etc")));
    }

    #[test]
    fn template_names_are_sanitised() {
        assert_eq!(
            sanitize_template_name("  My/Template: v2  "),
            "MyTemplate v2"
        );
        assert_eq!(sanitize_template_name("..."), "Untitled Template");
        assert_eq!(sanitize_template_name(""), "Untitled Template");
    }
}
