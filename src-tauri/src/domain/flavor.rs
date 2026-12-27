//! Text that is more than text: a link or a colour. Decided when an item is
//! stored, so that lists can be filtered by it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Link,
    Color,
}

/// Longer texts are never one link or colour.
const MAX_CHARS: usize = 2_000;

impl Flavor {
    pub fn as_str(self) -> &'static str {
        match self {
            Flavor::Link => "link",
            Flavor::Color => "color",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "link" => Some(Flavor::Link),
            "color" => Some(Flavor::Color),
            _ => None,
        }
    }

    /// `None` unless the whole text is one web address or one colour.
    pub fn of(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.len() > MAX_CHARS {
            None
        } else if is_link(text) {
            Some(Flavor::Link)
        } else if is_color(text) {
            Some(Flavor::Color)
        } else {
            None
        }
    }
}

fn is_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_alphanumeric() || c == '[')
            && !rest.contains(|c: char| c.is_whitespace() || c.is_control())
    })
}

/// `#rgb`, `#rrggbb` (both also with transparency), `rgb(…)` or `hsl(…)`.
fn is_color(text: &str) -> bool {
    if let Some(hex) = text.strip_prefix('#') {
        return hex.chars().all(|c| c.is_ascii_hexdigit())
            && match hex.len() {
                6 | 8 => true,
                // "#123" is more likely the number of an issue than a colour,
                // "#fff" and "#000" are not.
                3 | 4 => {
                    hex.contains(|c: char| c.is_ascii_alphabetic())
                        || hex.chars().all(|c| hex.starts_with(c))
                }
                _ => false,
            };
    }
    let lower = text.to_ascii_lowercase();
    ["rgb(", "rgba(", "hsl(", "hsla("].iter().any(|start| {
        lower
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(')'))
            .is_some_and(is_color_arguments)
    })
}

/// Three or four numbers, separated by commas, spaces or a slash.
fn is_color_arguments(args: &str) -> bool {
    let numbers: Vec<&str> = args
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    (3..=4).contains(&numbers.len())
        && numbers.iter().all(|n| {
            let n = n.strip_suffix('%').or(n.strip_suffix("deg")).unwrap_or(n);
            n.parse::<f64>().is_ok_and(f64::is_finite)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_web_addresses_are_links() {
        for t in ["https://example.com/a?b=c#d", " HTTP://localhost:1420\n"] {
            assert_eq!(Flavor::of(t), Some(Flavor::Link), "{t}");
        }
        for t in [
            "see https://example.com",
            "https://a.com https://b.com",
            "https://",
            "https:// a",
            "example.com",
            "file:///etc/hosts",
            "javascript:alert(1)",
        ] {
            assert_eq!(Flavor::of(t), None, "{t}");
        }
    }

    #[test]
    fn colour_codes_are_colours() {
        for t in [
            "#F5B942",
            "#fff",
            "#000",
            "#f5b94280",
            "rgb(245, 185, 66)",
            "rgb(245 185 66 / 50%)",
            "hsl(40deg, 90%, 61%)",
        ] {
            assert_eq!(Flavor::of(t), Some(Flavor::Color), "{t}");
        }
        for t in [
            "#123",
            "#1234",
            "#12345",
            "F5B942",
            "#ggg",
            "rgb(1,2)",
            "rgb()",
            "rgb(url(x),1,2)",
            "#fff;",
            "",
        ] {
            assert_eq!(Flavor::of(t), None, "{t}");
        }
    }
}
