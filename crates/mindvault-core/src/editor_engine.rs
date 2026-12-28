//! Pure-Rust CodeMirror 6-inspired Markdown editor engine:
//! - Fast O(log N) `LineIndex` for cursor & viewport math
//! - Stateful block scanner (`Frontmatter`, `CodeFence`, `MathBlock`, `Normal`)
//! - Lazy viewport-scoped inline Markdown tokenizer (only visible lines are tokenized)

/// Byte-offset line index for fast O(1) line slicing and O(log L) cursor lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    line_starts: Vec<usize>,
    len: usize,
}

impl LineIndex {
    pub fn build(text: &str) -> Self {
        let mut line_starts = vec![0usize];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        Self {
            line_starts,
            len: text.len(),
        }
    }

    #[inline]
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    #[inline]
    pub fn line_slice<'a>(&self, text: &'a str, line_idx: usize) -> &'a str {
        let start = *self.line_starts.get(line_idx).unwrap_or(&self.len);
        let raw_end = self
            .line_starts
            .get(line_idx + 1)
            .copied()
            .unwrap_or(self.len);
        let mut end = raw_end;
        if end > start && text.as_bytes().get(end - 1) == Some(&b'\n') {
            end -= 1;
        }
        if end > start && text.as_bytes().get(end - 1) == Some(&b'\r') {
            end -= 1;
        }
        &text[start..end]
    }

    /// Convert a UTF-16/char offset (such as `textarea.selectionStart`) into 1-based `(line, col)`.
    pub fn char_offset_to_line_col(&self, text: &str, char_offset: usize) -> (usize, usize) {
        let mut byte_idx = text.len();
        for (ci, (bi, _)) in text.char_indices().enumerate() {
            if ci == char_offset {
                byte_idx = bi;
                break;
            }
        }
        let line_idx = self
            .line_starts
            .partition_point(|&s| s <= byte_idx)
            .saturating_sub(1);
        let line_start = self.line_starts[line_idx];
        let col = text[line_start..byte_idx].chars().count() + 1;
        (line_idx + 1, col)
    }

    /// Compute the half-open `[start, end)` visible line range for viewport virtualization.
    pub fn visible_window(
        &self,
        scroll_top: f64,
        viewport_height: f64,
        line_height: f64,
        overscan: usize,
    ) -> (usize, usize) {
        let total = self.line_count();
        if total == 0 {
            return (0, 0);
        }
        let lh = line_height.max(12.0);
        let first = ((scroll_top / lh).floor().max(0.0) as usize).saturating_sub(overscan);
        let visible_cnt = ((viewport_height / lh).ceil().max(1.0) as usize) + overscan * 2 + 2;
        let start = first.min(total.saturating_sub(1));
        let end = (start + visible_cnt).min(total);
        (start, end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockLexState {
    Normal,
    Frontmatter,
    CodeFence { fence_char: char, fence_len: usize },
    MathBlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    HeadingMarker,
    HeadingText(u8),
    Bold,
    Italic,
    Strike,
    Highlight,
    InlineCode,
    MathInline,
    MathBlock,
    WikiLink,
    Embed,
    Link,
    Tag,
    ListMarker,
    BlockquoteMarker,
    CalloutTag,
    CodeFence,
    CodeContent,
    FrontmatterDelim,
    FrontmatterKey,
    FrontmatterValue,
    HtmlTag,
    TablePipe,
    Footnote,
    Hr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxSpan {
    pub kind: TokenKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenizedLine {
    pub line_number: usize,
    pub spans: Vec<SyntaxSpan>,
}

/// Tokenize only the visible `[vis_start..vis_end)` lines while maintaining accurate multi-line
/// block state (`Frontmatter`, `CodeFence`, `MathBlock`) from line 0.
pub fn tokenize_visible_lines(
    text: &str,
    index: &LineIndex,
    vis_start: usize,
    vis_end: usize,
) -> Vec<TokenizedLine> {
    let total = index.line_count();
    let end = vis_end.min(total);
    let start = vis_start.min(end);
    let mut out = Vec::with_capacity(end.saturating_sub(start));
    let mut state = BlockLexState::Normal;

    for line_idx in 0..end {
        let line = index.line_slice(text, line_idx);
        let (next_state, tokens_opt) = step_line(line, line_idx, state, line_idx >= start);
        state = next_state;
        if let Some(spans) = tokens_opt {
            out.push(TokenizedLine {
                line_number: line_idx + 1,
                spans,
            });
        }
    }
    out
}

fn step_line(
    line: &str,
    line_idx: usize,
    state: BlockLexState,
    emit: bool,
) -> (BlockLexState, Option<Vec<SyntaxSpan>>) {
    let trimmed = line.trim();

    match state {
        BlockLexState::Frontmatter => {
            if trimmed == "---" || trimmed == "..." {
                let spans = emit.then(|| {
                    vec![SyntaxSpan {
                        kind: TokenKind::FrontmatterDelim,
                        text: line.to_string(),
                    }]
                });
                return (BlockLexState::Normal, spans);
            }
            let spans = emit.then(|| {
                if let Some((k, v)) = line.split_once(':') {
                    vec![
                        SyntaxSpan {
                            kind: TokenKind::FrontmatterKey,
                            text: format!("{k}:"),
                        },
                        SyntaxSpan {
                            kind: TokenKind::FrontmatterValue,
                            text: v.to_string(),
                        },
                    ]
                } else {
                    vec![SyntaxSpan {
                        kind: TokenKind::FrontmatterValue,
                        text: line.to_string(),
                    }]
                }
            });
            return (BlockLexState::Frontmatter, spans);
        }
        BlockLexState::CodeFence {
            fence_char,
            fence_len,
        } => {
            let close_count = trimmed.chars().take_while(|&c| c == fence_char).count();
            if close_count >= fence_len && trimmed[close_count..].trim().is_empty() {
                let spans = emit.then(|| {
                    vec![SyntaxSpan {
                        kind: TokenKind::CodeFence,
                        text: line.to_string(),
                    }]
                });
                return (BlockLexState::Normal, spans);
            }
            let spans = emit.then(|| {
                vec![SyntaxSpan {
                    kind: TokenKind::CodeContent,
                    text: line.to_string(),
                }]
            });
            return (state, spans);
        }
        BlockLexState::MathBlock => {
            if trimmed == "$$" {
                let spans = emit.then(|| {
                    vec![SyntaxSpan {
                        kind: TokenKind::MathBlock,
                        text: line.to_string(),
                    }]
                });
                return (BlockLexState::Normal, spans);
            }
            let spans = emit.then(|| {
                vec![SyntaxSpan {
                    kind: TokenKind::MathBlock,
                    text: line.to_string(),
                }]
            });
            return (BlockLexState::MathBlock, spans);
        }
        BlockLexState::Normal => {}
    }

    // Check transitions out of Normal state
    if line_idx == 0 && trimmed == "---" {
        let spans = emit.then(|| {
            vec![SyntaxSpan {
                kind: TokenKind::FrontmatterDelim,
                text: line.to_string(),
            }]
        });
        return (BlockLexState::Frontmatter, spans);
    }

    if let Some(first_ch) = trimmed.chars().next() {
        if first_ch == '`' || first_ch == '~' {
            let count = trimmed.chars().take_while(|&c| c == first_ch).count();
            if count >= 3 {
                let spans = emit.then(|| {
                    vec![SyntaxSpan {
                        kind: TokenKind::CodeFence,
                        text: line.to_string(),
                    }]
                });
                return (
                    BlockLexState::CodeFence {
                        fence_char: first_ch,
                        fence_len: count,
                    },
                    spans,
                );
            }
        }
    }

    if trimmed.starts_with("$$") {
        let is_single_line = trimmed.len() > 2 && trimmed[2..].trim_end().ends_with("$$");
        let spans = emit.then(|| {
            vec![SyntaxSpan {
                kind: TokenKind::MathBlock,
                text: line.to_string(),
            }]
        });
        return (
            if is_single_line {
                BlockLexState::Normal
            } else {
                BlockLexState::MathBlock
            },
            spans,
        );
    }

    if !emit {
        return (BlockLexState::Normal, None);
    }

    (BlockLexState::Normal, Some(tokenize_normal_line(line)))
}

fn tokenize_normal_line(line: &str) -> Vec<SyntaxSpan> {
    if line.is_empty() {
        return vec![SyntaxSpan {
            kind: TokenKind::Plain,
            text: String::new(),
        }];
    }

    let trimmed = line.trim();
    if trimmed == "---" || trimmed == "***" || trimmed == "___" {
        return vec![SyntaxSpan {
            kind: TokenKind::Hr,
            text: line.to_string(),
        }];
    }

    // ATX Headings (# .. ######)
    let leading_ws = line.len() - line.trim_start().len();
    let after_ws = &line[leading_ws..];
    let hashes = after_ws.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) && after_ws.as_bytes().get(hashes) == Some(&b' ') {
        let marker_end = leading_ws + hashes + 1;
        return vec![
            SyntaxSpan {
                kind: TokenKind::HeadingMarker,
                text: line[..marker_end].to_string(),
            },
            SyntaxSpan {
                kind: TokenKind::HeadingText(hashes as u8),
                text: line[marker_end..].to_string(),
            },
        ];
    }

    let mut spans = Vec::new();
    let mut rest = line;

    // Blockquote / Callout prefix
    if after_ws.starts_with('>') {
        let gt_end = leading_ws + 1 + usize::from(after_ws.as_bytes().get(1) == Some(&b' '));
        spans.push(SyntaxSpan {
            kind: TokenKind::BlockquoteMarker,
            text: line[..gt_end].to_string(),
        });
        rest = &line[gt_end..];
        if let Some(after_callout) = rest.strip_prefix("[!") {
            if let Some(close) = after_callout.find(']') {
                let end = 2 + close + 1;
                spans.push(SyntaxSpan {
                    kind: TokenKind::CalloutTag,
                    text: rest[..end].to_string(),
                });
                rest = &rest[end..];
            }
        }
    } else if let Some(list_end) = detect_list_prefix(after_ws) {
        let end = leading_ws + list_end;
        spans.push(SyntaxSpan {
            kind: TokenKind::ListMarker,
            text: line[..end].to_string(),
        });
        rest = &line[end..];
    } else if after_ws.starts_with(": ") {
        let end = leading_ws + 2;
        spans.push(SyntaxSpan {
            kind: TokenKind::ListMarker,
            text: line[..end].to_string(),
        });
        rest = &line[end..];
    } else if after_ws.starts_with("[^") {
        if let Some(close) = after_ws.find("]:") {
            let end = leading_ws + close + 2;
            spans.push(SyntaxSpan {
                kind: TokenKind::Footnote,
                text: line[..end].to_string(),
            });
            rest = &line[end..];
        }
    }

    tokenize_inline_spans(rest, &mut spans);
    if spans.is_empty() {
        spans.push(SyntaxSpan {
            kind: TokenKind::Plain,
            text: line.to_string(),
        });
    }
    spans
}

fn detect_list_prefix(s: &str) -> Option<usize> {
    if let Some(after) = s
        .strip_prefix("- [ ] ")
        .or_else(|| s.strip_prefix("- [x] "))
        .or_else(|| s.strip_prefix("- [X] "))
    {
        return Some(s.len() - after.len());
    }
    if s.starts_with("- ") || s.starts_with("* ") || s.starts_with("+ ") {
        return Some(2);
    }
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0
        && (s.as_bytes().get(digits) == Some(&b'.') || s.as_bytes().get(digits) == Some(&b')'))
        && s.as_bytes().get(digits + 1) == Some(&b' ')
    {
        return Some(digits + 2);
    }
    None
}

fn tokenize_inline_spans(text: &str, out: &mut Vec<SyntaxSpan>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut plain_start = 0usize;

    let flush_plain = |start: usize, end: usize, out: &mut Vec<SyntaxSpan>| {
        if end > start {
            out.push(SyntaxSpan {
                kind: TokenKind::Plain,
                text: text[start..end].to_string(),
            });
        }
    };

    while i < bytes.len() {
        // ![[Embed]]
        if text[i..].starts_with("![[") {
            if let Some(rel_end) = text[i + 3..].find("]]") {
                flush_plain(plain_start, i, out);
                let end = i + 3 + rel_end + 2;
                out.push(SyntaxSpan {
                    kind: TokenKind::Embed,
                    text: text[i..end].to_string(),
                });
                i = end;
                plain_start = i;
                continue;
            }
        }
        // [[WikiLink]]
        if text[i..].starts_with("[[") {
            if let Some(rel_end) = text[i + 2..].find("]]") {
                flush_plain(plain_start, i, out);
                let end = i + 2 + rel_end + 2;
                out.push(SyntaxSpan {
                    kind: TokenKind::WikiLink,
                    text: text[i..end].to_string(),
                });
                i = end;
                plain_start = i;
                continue;
            }
        }
        // ![alt](url) image
        if text[i..].starts_with("![") && !text[i..].starts_with("![[") {
            if let Some(mid) = text[i + 2..].find("](") {
                let after_mid = i + 2 + mid + 2;
                if let Some(end_paren) = text[after_mid..].find(')') {
                    flush_plain(plain_start, i, out);
                    let end = after_mid + end_paren + 1;
                    out.push(SyntaxSpan {
                        kind: TokenKind::Embed,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }
        // [label](url) link
        if bytes[i] == b'[' && !text[i..].starts_with("[[") && !text[i..].starts_with("[^") {
            if let Some(mid) = text[i + 1..].find("](") {
                let after_mid = i + 1 + mid + 2;
                if let Some(end_paren) = text[after_mid..].find(')') {
                    flush_plain(plain_start, i, out);
                    let end = after_mid + end_paren + 1;
                    out.push(SyntaxSpan {
                        kind: TokenKind::Link,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }
        // [^footnote]
        if text[i..].starts_with("[^") {
            if let Some(rel_end) = text[i + 2..].find(']') {
                flush_plain(plain_start, i, out);
                let end = i + 2 + rel_end + 1;
                out.push(SyntaxSpan {
                    kind: TokenKind::Footnote,
                    text: text[i..end].to_string(),
                });
                i = end;
                plain_start = i;
                continue;
            }
        }
        // | table pipe
        if bytes[i] == b'|' {
            flush_plain(plain_start, i, out);
            out.push(SyntaxSpan {
                kind: TokenKind::TablePipe,
                text: "|".to_string(),
            });
            i += 1;
            plain_start = i;
            continue;
        }
        // `inline code`
        if bytes[i] == b'`' {
            if let Some(rel_end) = text[i + 1..].find('`') {
                flush_plain(plain_start, i, out);
                let end = i + 1 + rel_end + 1;
                out.push(SyntaxSpan {
                    kind: TokenKind::InlineCode,
                    text: text[i..end].to_string(),
                });
                i = end;
                plain_start = i;
                continue;
            }
        }
        // $math$
        if bytes[i] == b'$' && !text[i..].starts_with("$$") {
            if let Some(rel_end) = text[i + 1..].find('$') {
                if rel_end > 0 {
                    flush_plain(plain_start, i, out);
                    let end = i + 1 + rel_end + 1;
                    out.push(SyntaxSpan {
                        kind: TokenKind::MathInline,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }
        // **bold**
        if text[i..].starts_with("**") {
            if let Some(rel_end) = text[i + 2..].find("**") {
                if rel_end > 0 {
                    flush_plain(plain_start, i, out);
                    let end = i + 2 + rel_end + 2;
                    out.push(SyntaxSpan {
                        kind: TokenKind::Bold,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }
        // ~~strike~~
        if text[i..].starts_with("~~") {
            if let Some(rel_end) = text[i + 2..].find("~~") {
                if rel_end > 0 {
                    flush_plain(plain_start, i, out);
                    let end = i + 2 + rel_end + 2;
                    out.push(SyntaxSpan {
                        kind: TokenKind::Strike,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }
        // ==highlight==
        if text[i..].starts_with("==") {
            if let Some(rel_end) = text[i + 2..].find("==") {
                if rel_end > 0 {
                    flush_plain(plain_start, i, out);
                    let end = i + 2 + rel_end + 2;
                    out.push(SyntaxSpan {
                        kind: TokenKind::Highlight,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }
        // *italic*
        if bytes[i] == b'*' && !text[i..].starts_with("**") {
            if let Some(rel_end) = text[i + 1..].find('*') {
                if rel_end > 0 {
                    flush_plain(plain_start, i, out);
                    let end = i + 1 + rel_end + 1;
                    out.push(SyntaxSpan {
                        kind: TokenKind::Italic,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }
        // #tag
        if bytes[i] == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            let tag_len = text[i + 1..]
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-' || *b == b'/')
                .count();
            if tag_len > 0 {
                flush_plain(plain_start, i, out);
                let end = i + 1 + tag_len;
                out.push(SyntaxSpan {
                    kind: TokenKind::Tag,
                    text: text[i..end].to_string(),
                });
                i = end;
                plain_start = i;
                continue;
            }
        }
        // <html_tag>
        if bytes[i] == b'<' {
            if let Some(rel_end) = text[i + 1..].find('>') {
                if rel_end > 0 && rel_end < 32 {
                    flush_plain(plain_start, i, out);
                    let end = i + 1 + rel_end + 1;
                    out.push(SyntaxSpan {
                        kind: TokenKind::HtmlTag,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                    plain_start = i;
                    continue;
                }
            }
        }

        // Advance by one UTF-8 char
        let ch_len = text[i..].chars().next().map_or(1, char::len_utf8);
        i += ch_len;
    }

    flush_plain(plain_start, bytes.len(), out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_index_and_visible_window() {
        let doc = "# Title\n\nHello **world** and [[Note]]\n```rust\nfn main() {}\n```";
        let idx = LineIndex::build(doc);
        assert_eq!(idx.line_count(), 6);
        assert_eq!(idx.line_slice(doc, 0), "# Title");
        assert_eq!(idx.char_offset_to_line_col(doc, 9), (3, 1));
        let (s, e) = idx.visible_window(0.0, 400.0, 24.0, 2);
        assert_eq!((s, e), (0, 6));
    }

    #[test]
    fn tokenizes_blocks_and_inline_precisely() {
        let doc = "---\ntitle: Test\n---\n# Heading\nUse **bold**, $x^2$, and ![[Schema]]";
        let idx = LineIndex::build(doc);
        let lines = tokenize_visible_lines(doc, &idx, 0, 5);
        assert_eq!(lines[1].spans[0].kind, TokenKind::FrontmatterKey);
        assert_eq!(lines[3].spans[0].kind, TokenKind::HeadingMarker);
        assert_eq!(lines[3].spans[1].kind, TokenKind::HeadingText(1));
        assert!(lines[4].spans.iter().any(|s| s.kind == TokenKind::Bold));
        assert!(lines[4].spans.iter().any(|s| s.kind == TokenKind::MathInline));
        assert!(lines[4].spans.iter().any(|s| s.kind == TokenKind::Embed));
    }
}
