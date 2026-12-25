use cosmic::{
    cosmic_theme,
    iced::core::text::Span,
    iced::{
        Font,
        font::{Style, Weight},
    },
};

// Handle break lines, etc. in the future
// Used only in `parse_html` function
fn _prepare_html(text: &str) -> String {
    let text = text
        // handle break lines
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");

    text.to_owned()
}

// Sanitize only tags allowed by Freedesktop Notification Specifications
// https://specifications.freedesktop.org/notification/1.2/markup.html
// TODO: impl <img> tag handling
fn sanitize_html(tags: &[String], content: &str) -> Span<'static> {
    let mut font = Font::default();
    let mut span = Span::new(content.to_owned());

    for tag in tags {
        match tag.as_str() {
            "b" => font.weight = Weight::Bold,
            "i" => font.style = Style::Italic,
            "u" => span = span.underline(true),
            "a" => {
                let theme = cosmic_theme::Theme::preferred_theme();
                span = span.underline(true).color(theme.accent_text_color());
            }
            _ => {}
        }
    }

    span.font(font)
}

fn _handle_recursive(
    handle: &tl::NodeHandle,
    parser: &tl::Parser,
    tags: &mut Vec<String>,
    buffer: &mut Vec<Span<'static>>,
) {
    if let Some(node) = handle.get(parser) {
        match node {
            tl::Node::Tag(tag) => {
                let tag_name = tag.name().as_utf8_str();
                tags.push(tag_name.into_owned());

                tag.children().top().iter().for_each(|t| {
                    _handle_recursive(t, parser, tags, buffer);
                });

                tags.pop();
            }
            tl::Node::Raw(bytes) => {
                buffer.push(sanitize_html(tags, &bytes.as_utf8_str()));
            }
            _ => {}
        }
    }
}

pub fn html_to_spans(text: &str) -> Vec<Span<'static>> {
    let mut buffer = Vec::new();
    let html = _prepare_html(text);
    let dom = tl::parse(&html, tl::ParserOptions::default());

    if let Ok(vdom) = dom {
        let parser = vdom.parser();
        let elements = vdom.children();
        let mut tags = Vec::new();

        for node_handle in elements {
            _handle_recursive(node_handle, parser, &mut tags, &mut buffer);
        }
    }

    buffer
}

/// Cuts `spans` after `max_lines` lines or `max_chars` characters, whichever
/// comes first, and ends the cut text with an ellipsis. Working on parsed spans
/// means no markup tag can be cut in half.
pub fn truncate_spans(
    spans: Vec<Span<'static>>,
    max_lines: usize,
    max_chars: usize,
) -> Vec<Span<'static>> {
    let (mut lines, mut chars) = (1, 0);
    let mut kept = Vec::with_capacity(spans.len());

    for mut span in spans {
        let cut = span.text.char_indices().find_map(|(i, c)| {
            if chars == max_chars || (c == '\n' && lines == max_lines) {
                return Some(i);
            }
            chars += 1;
            lines += usize::from(c == '\n');
            None
        });

        if let Some(cut) = cut {
            span.text = format!("{}\u{2026}", span.text[..cut].trim_end()).into();
            kept.push(span);
            break;
        }
        kept.push(span);
    }

    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(texts: &[&str], max_lines: usize, max_chars: usize) -> String {
        let spans = texts.iter().map(|t| Span::new(t.to_string())).collect();
        truncate_spans(spans, max_lines, max_chars)
            .iter()
            .map(|s| s.text.as_ref())
            .collect()
    }

    #[test]
    fn short_text_is_unchanged() {
        assert_eq!(cut(&["one\n", "two"], 2, 7), "one\ntwo");
    }

    #[test]
    fn cuts_at_the_character_limit_across_spans() {
        assert_eq!(cut(&["abc", "d\u{e9}f", "ghi"], 8, 5), "abcd\u{e9}\u{2026}");
        assert_eq!(cut(&["abc", "def"], 8, 3), "abc\u{2026}");
    }

    #[test]
    fn cuts_at_the_line_limit() {
        assert_eq!(cut(&["1\n2\n", "3\n4"], 2, 100), "1\n2\u{2026}");
    }
}
