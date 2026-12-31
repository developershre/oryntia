use dioxus::prelude::*;

pub(super) fn count_find_matches(content: &str, query: &str, match_case: bool) -> usize {
    let q = query.trim();
    if q.is_empty() {
        return 0;
    }
    if match_case {
        content.matches(q).count()
    } else {
        content.to_ascii_lowercase().matches(&q.to_ascii_lowercase()).count()
    }
}

pub(super) fn find_match_ranges(content: &str, query: &str, match_case: bool) -> Vec<(usize, usize)> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    if match_case {
        content.match_indices(q).map(|(i, m)| (i, i + m.len())).collect()
    } else {
        let lower_c = content.to_ascii_lowercase();
        let lower_q = q.to_ascii_lowercase();
        lower_c
            .match_indices(&lower_q)
            .filter_map(|(i, _)| content.get(i..i + q.len()).map(|_| (i, i + q.len())))
            .collect()
    }
}

pub(super) fn replace_nth_match(
    content: &str,
    query: &str,
    replacement: &str,
    idx: usize,
    match_case: bool,
) -> String {
    let ranges = find_match_ranges(content, query, match_case);
    if ranges.is_empty() {
        return content.to_string();
    }
    let (start, end) = ranges[idx % ranges.len()];
    let mut out = String::with_capacity(content.len() + replacement.len());
    out.push_str(&content[..start]);
    out.push_str(replacement);
    out.push_str(&content[end..]);
    out
}

pub(super) fn replace_all_matches(
    content: &str,
    query: &str,
    replacement: &str,
    match_case: bool,
) -> String {
    let ranges = find_match_ranges(content, query, match_case);
    if ranges.is_empty() {
        return content.to_string();
    }
    let mut out = String::with_capacity(content.len());
    let mut last = 0;
    for (start, end) in ranges {
        out.push_str(&content[last..start]);
        out.push_str(replacement);
        last = end;
    }
    out.push_str(&content[last..]);
    out
}

pub(super) fn focus_find_match(idx: usize, query: &str, forward: bool, match_case: bool) {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return;
    }
    let Ok(json_q) = serde_json::to_string(trimmed) else {
        return;
    };
    let backwards = if forward { "false" } else { "true" };
    let case_flag = if match_case { "true" } else { "false" };
    let js = format!(
        r#"requestAnimationFrame(() => {{
            const marks = document.querySelectorAll('[data-find-match="true"]');
            if (marks.length > 0) {{
                marks.forEach((m) => {{
                    m.removeAttribute('data-find-active');
                    m.classList.remove('bg-orange-500/80', 'text-white', 'ring-1', 'ring-orange-400');
                    m.classList.add('bg-yellow-400/35');
                }});
                const target = marks[{idx} % marks.length];
                target.setAttribute('data-find-active', 'true');
                target.classList.remove('bg-yellow-400/35');
                target.classList.add('bg-orange-500/80', 'text-white', 'ring-1', 'ring-orange-400');
                target.scrollIntoView({{ block: 'center', behavior: 'smooth' }});
            }}
            const ta = document.querySelector('textarea[data-note-editor="true"]');
            if (ta && typeof ta.value === 'string') {{
                const q = {json_q};
                const hay = {case_flag} ? ta.value : ta.value.toLowerCase();
                const needle = {case_flag} ? q : q.toLowerCase();
                const positions = [];
                let pos = 0;
                while (needle.length > 0) {{
                    const found = hay.indexOf(needle, pos);
                    if (found === -1) break;
                    positions.push(found);
                    pos = found + needle.length;
                }}
                if (positions.length > 0) {{
                    const start = positions[{idx} % positions.length];
                    ta.setSelectionRange(start, start + q.length);
                }}
            }} else if (marks.length === 0 && window.find) {{
                window.find({json_q}, {case_flag}, {backwards}, true, false, false, false);
            }}
        }});"#
    );
    let _ = document::eval(&js);
}
