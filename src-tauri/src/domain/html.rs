//! The plain-text form of copied HTML, for search, list labels and the
//! dedupe key when the source app offered no plain text of its own.

/// Elements whose content is never shown to a reader.
const HIDDEN: &[&str] = &["script", "style", "head", "title", "template", "noscript"];

/// Elements that end a line of text.
const BLOCKS: &[&str] = &[
    "p",
    "div",
    "br",
    "li",
    "ul",
    "ol",
    "tr",
    "table",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "pre",
    "blockquote",
    "section",
    "article",
    "hr",
];

/// Strips tags, comments and hidden elements, decodes common entities and
/// collapses white space, one line per block element.
pub fn to_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        push_text(&mut out, &rest[..open]);
        rest = &rest[open..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let after = &rest[1..];
        if !after.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            push_text(&mut out, "<");
            rest = after;
            continue;
        }
        let Some(close) = tag_end(after) else {
            rest = "";
            break;
        };
        let tag = &after[..close];
        rest = &after[close + 1..];
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if BLOCKS.contains(&name.as_str()) && !out.is_empty() && !out.ends_with('\n') {
            out.truncate(out.trim_end().len());
            out.push('\n');
        }
        if HIDDEN.contains(&name.as_str()) && !tag.starts_with('/') && !tag.ends_with('/') {
            rest = skip_element(rest, &name);
        }
    }
    push_text(&mut out, rest);
    out.trim().to_string()
}

/// Where the tag's `>` is, ignoring any inside quoted attribute values.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in tag.char_indices() {
        match (quote, c) {
            (Some(q), _) if q == c => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// What follows the matching `</name`; everything is hidden if there is none.
fn skip_element<'a>(html: &'a str, name: &str) -> &'a str {
    let mut from = 0;
    while let Some(i) = html[from..].find("</") {
        let start = from + i;
        let after = &html[start + 2..];
        if after
            .get(..name.len())
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
        {
            return &html[start..];
        }
        from = start + 2;
    }
    ""
}

fn push_text(out: &mut String, raw: &str) {
    for c in decode_entities(raw).chars() {
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with([' ', '\n']) {
            out.push(' ');
        }
    }
}

fn decode_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let decoded = rest
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| Some((entity(&rest[1..end])?, end)));
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code).filter(|c| *c != '\0');
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "copy" => '©',
        _ => return None,
    })
}

/// Wraps an HTML fragment in the Windows `HTML Format` header, whose offsets
/// count bytes.
#[cfg(any(windows, test))]
pub fn cf_html(fragment: &str) -> String {
    const START: &str = "<html><body><!--StartFragment-->";
    const END: &str = "<!--EndFragment--></body></html>\0";
    let header = |a: usize, b: usize, c: usize, d: usize| {
        format!(
            "Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\n\
             StartFragment:{c:010}\r\nEndFragment:{d:010}\r\n"
        )
    };
    let start_html = header(0, 0, 0, 0).len();
    let start = start_html + START.len();
    let end = start + fragment.len();
    let end_html = end + END.len() - 1;
    let header = header(start_html, end_html, start, end);
    format!("{header}{START}{fragment}{END}")
}

#[cfg(test)]
mod tests {
    use super::{cf_html, to_text};

    #[test]
    fn cf_html_offsets_slice_out_the_fragment() {
        for fragment in ["<b>hi</b>", "<p>Élan – 日本 🐦</p>", ""] {
            let all = cf_html(fragment);
            let offset = |name: &str| -> usize {
                let line = all.lines().find_map(|l| l.strip_prefix(name)).unwrap();
                line.parse().unwrap()
            };
            let slice = |from: &str, to: &str| &all.as_bytes()[offset(from)..offset(to)];
            assert_eq!(slice("StartFragment:", "EndFragment:"), fragment.as_bytes());
            let html = std::str::from_utf8(slice("StartHTML:", "EndHTML:")).unwrap();
            assert!(html.starts_with("<html>") && html.ends_with("</html>"));
        }
    }

    #[test]
    fn tags_become_lines_and_spaces_collapse() {
        assert_eq!(
            to_text("<h1>Opening\n  hours</h1><p><b>Tuesday</b> to&nbsp;Saturday</p>"),
            "Opening hours\nTuesday to Saturday"
        );
    }

    #[test]
    fn hidden_content_is_dropped() {
        assert_eq!(
            to_text(
                "<html><head><title>t</title></head><STYLE>p{}</STYLE><!-- x --><p>Hi<script>if (a<b) {}</script></p>"
            ),
            "Hi"
        );
        assert_eq!(to_text("a<style>never closed"), "a");
    }

    #[test]
    fn entities_and_odd_input() {
        assert_eq!(
            to_text("a &lt; b &amp;&#33;&#x21; &bogus; &"),
            "a < b &!! &bogus; &"
        );
        assert_eq!(to_text("1 < 2"), "1 < 2");
        assert_eq!(to_text("<a title=\"x > y\">é</a>"), "é");
        assert_eq!(to_text("cut <b"), "cut");
        assert_eq!(to_text("<style>é</é"), "");
        assert_eq!(to_text(""), "");
    }
}
