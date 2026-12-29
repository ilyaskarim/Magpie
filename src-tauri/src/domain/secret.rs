//! Recognises text that is likely a password, a key or a card number. It
//! errs towards "no": a missed secret is kept like any other copy, but an
//! ordinary text taken for one would be deleted.

use super::flavor::Flavor;

/// A key is looked for in snippets up to this long, such as an `.env` file.
/// In longer texts it is more likely an example.
const MAX_SNIPPET_BYTES: usize = 4_000;
/// A longer word is data, not a password.
const MAX_WORD_CHARS: usize = 128;
const MIN_PASSWORD_CHARS: usize = 8;
const MIN_RANDOM_CHARS: usize = 16;

/// These also stand between ordinary words, in names, dates and code.
const JOINS: &str = "._-+()<>[]{}:;,'\"=/\\";

/// How the keys of well-known services start, how many characters follow at
/// least, and whether `_` and `-` can be among them.
const KEYS: &[(&str, usize, bool)] = &[
    ("ghp_", 30, false),
    ("gho_", 30, false),
    ("ghu_", 30, false),
    ("ghs_", 30, false),
    ("ghr_", 30, false),
    ("github_pat_", 40, true),
    ("glpat-", 20, true),
    ("sk_live_", 16, false),
    ("sk_test_", 16, false),
    ("rk_live_", 16, false),
    ("rk_test_", 16, false),
    ("whsec_", 24, false),
    ("sk-ant-", 20, true),
    ("sk-proj-", 20, true),
    ("sk-svcacct-", 20, true),
    ("sk-or-v1-", 32, false),
    ("xoxb-", 20, true),
    ("xoxp-", 20, true),
    ("xoxa-", 20, true),
    ("xoxr-", 20, true),
    ("xoxs-", 20, true),
    ("xapp-", 20, true),
    ("SG.", 22, true),
    ("AIza", 35, true),
    ("ya29.", 30, true),
    ("GOCSPX-", 20, true),
    ("npm_", 36, false),
    ("pypi-", 50, true),
    ("hf_", 30, false),
    ("shpat_", 32, false),
    ("dop_v1_", 64, false),
    ("AGE-SECRET-KEY-1", 50, false),
];

/// Whether `text` is likely a secret. Says nothing about which kind, so that
/// nothing about it can end up in a log.
pub fn is_secret(text: &str) -> bool {
    let text = text.trim();
    has_private_key(text)
        || (text.len() <= MAX_SNIPPET_BYTES && has_known_key(text))
        || is_card_number(text)
        || is_password(text)
}

/// `-----BEGIN … PRIVATE KEY-----`, also the "BLOCK" of PGP, with a key after
/// it: source code and instructions often name only the first line.
fn has_private_key(text: &str) -> bool {
    text.split("-----BEGIN ").skip(1).any(|rest| {
        rest.split_once("-----").is_some_and(|(label, body)| {
            label
                .strip_suffix(" BLOCK")
                .unwrap_or(label)
                .ends_with("PRIVATE KEY")
                && !label.contains('\n')
                && has_key_material(body)
        })
    })
}

/// Whether a key starts in what follows the first line of a key block. Line
/// ends can be written as `\n`, and lines such as "Proc-Type: 4,ENCRYPTED"
/// can come first.
fn has_key_material(rest: &str) -> bool {
    let start: String = rest.chars().take(2_000).collect();
    let start = start.replace("\\r", "").replace("\\n", "\n");
    let body = start.split("-----").next().unwrap_or_default();
    let is_base64 = |text: &str| {
        text.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
            && text.contains(|c: char| c.is_ascii_lowercase())
            // Not only the capital of an ordinary word.
            && text.bytes().skip(1).any(|b| b.is_ascii_uppercase())
    };
    // A whole line of a key, wherever it is, also in quotes.
    let has_full_line = body
        .split_whitespace()
        .take(60)
        .map(|word| word.trim_matches(['"', '\'', '`', ',', '+', '\\']))
        .any(|word| word.len() >= 40 && is_base64(word));
    let is_header = |line: &str| {
        line.split_once(':')
            .is_some_and(|(name, _)| name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    };
    // Or a shorter one, right where it belongs.
    let mut lines = body.split('\n').map(str::trim);
    has_full_line
        || (lines.next() == Some("")
            && lines
                .find(|line| !line.is_empty() && !is_header(line))
                .is_some_and(is_base64))
}

/// What follows each `prefix` that starts a word.
fn after<'a>(text: &'a str, prefix: &'a str) -> impl Iterator<Item = &'a str> {
    text.match_indices(prefix)
        .filter(|(at, _)| !text[..*at].ends_with(char::is_alphanumeric))
        .map(move |(at, _)| &text[at + prefix.len()..])
}

/// The start of `text` made of letters, digits and, if `wide`, `_` and `-`.
fn token(text: &str, wide: bool) -> &str {
    let end = text.find(|c: char| !(c.is_ascii_alphanumeric() || (wide && "_-".contains(c))));
    &text[..end.unwrap_or(text.len())]
}

/// A placeholder such as "xxxxxxxx" is not a key.
fn is_varied(key: &str) -> bool {
    let mut chars: Vec<char> = key.chars().collect();
    chars.sort_unstable();
    chars.dedup();
    chars.len() >= 5
}

fn has_known_key(text: &str) -> bool {
    let listed = KEYS.iter().any(|&(prefix, min, wide)| {
        after(text, prefix).any(|rest| {
            let key = token(rest, wide);
            key.len() >= min && is_varied(key)
        })
    });
    // Always 16 capitals and digits after these.
    let aws = ["AKIA", "ASIA"].iter().any(|prefix| {
        after(text, prefix).any(|rest| {
            let key = token(rest, true);
            key.len() == 16
                && is_varied(key)
                && key
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        })
    });
    // Older OpenAI keys: the prefix alone also starts ordinary names.
    let openai = after(text, "sk-").any(|rest| {
        let key = token(rest, false);
        key.len() >= 32 && Classes::of(key).alphanumeric() == 3
    });
    listed || aws || openai || after(text, "eyJ").any(is_web_token)
}

/// The rest of a JSON Web Token after its first "eyJ": three parts, of which
/// the first two are JSON objects.
fn is_web_token(rest: &str) -> bool {
    let mut parts = rest.splitn(3, '.');
    let mut next = || parts.next().unwrap_or_default();
    let (head, body, signature) = (next(), next(), next());
    head.len() >= 10
        && token(head, true) == head
        && body.starts_with("eyJ")
        && token(body, true) == body
        && token(signature, true).len() >= 20
}

fn is_card_number(text: &str) -> bool {
    let mut digits = Vec::new();
    for c in text.chars() {
        match c.to_digit(10) {
            Some(d) => digits.push(d),
            None if matches!(c, ' ' | '\u{a0}' | '-') => {}
            None => return false,
        }
        if digits.len() > 19 {
            return false;
        }
    }
    // Cards with 13 digits are gone, but every barcode of a product has 13.
    digits.len() >= 14 && has_known_issuer(&digits) && passes_luhn(&digits)
}

/// Whether a card network uses this start with this length.
fn has_known_issuer(digits: &[u32]) -> bool {
    let start = digits[..4].iter().fold(0, |n, d| n * 10 + d);
    match digits.len() {
        // American Express.
        15 if matches!(start / 100, 34 | 37) => true,
        // Diners Club.
        14 if matches!(start / 10, 300..=305) || matches!(start / 100, 36 | 38 | 39) => true,
        // Mastercard.
        16 if matches!(start, 5100..=5599 | 2221..=2720) => true,
        // Visa.
        16 | 19 if start / 1000 == 4 => true,
        // Discover, JCB and UnionPay.
        16..=19 => {
            matches!(start, 6011 | 6440..=6599 | 3528..=3589 | 6200..=6299) || maestro(start)
        }
        _ => maestro(start),
    }
}

fn maestro(start: u32) -> bool {
    matches!(start, 5018 | 5020 | 5038 | 5893 | 6304 | 6759 | 6761..=6763)
}

fn passes_luhn(digits: &[u32]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| match i % 2 {
            0 => d,
            _ if d > 4 => d * 2 - 9,
            _ => d * 2,
        })
        .sum();
    sum.is_multiple_of(10)
}

/// Which kinds of characters a word has.
#[derive(Default)]
struct Classes {
    upper: bool,
    lower: bool,
    digit: bool,
    symbol: bool,
}

impl Classes {
    fn of(word: &str) -> Self {
        let mut found = Self::default();
        for c in word.chars() {
            found.upper |= c.is_uppercase();
            found.lower |= c.is_lowercase();
            found.digit |= c.is_ascii_digit();
            found.symbol |= c.is_ascii_punctuation();
        }
        found
    }

    /// How many of capitals, small letters and digits there are.
    fn alphanumeric(&self) -> usize {
        [self.upper, self.lower, self.digit]
            .iter()
            .filter(|&&has| has)
            .count()
    }
}

/// A single word that looks like a password or a token.
fn is_password(word: &str) -> bool {
    let word = word
        .strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
        .unwrap_or(word);
    let chars = word.chars().count();
    if !(MIN_PASSWORD_CHARS..=MAX_WORD_CHARS).contains(&chars)
        || word.contains(|c: char| c.is_whitespace() || c.is_control() || has_no_spaces(c))
        || is_ordinary(word)
    {
        return false;
    }
    let classes = Classes::of(word);
    let has_all = classes.alphanumeric() == 3 && classes.symbol;
    (has_all && (is_apple_password(word) || !is_compound(word)))
        || (chars >= MIN_RANDOM_CHARS && looks_random(word, &classes))
}

/// Of a script that puts no spaces between words, so that a whole sentence
/// looks like one: Chinese, Japanese, Thai, Lao, Tibetan, Burmese and Khmer.
fn has_no_spaces(c: char) -> bool {
    matches!(u32::from(c),
        0x0E00..=0x109F | 0x1780..=0x17FF | 0x3000..=0x31FF | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// Things that mix characters like a password does, but are none.
fn is_ordinary(word: &str) -> bool {
    let word = word.trim_matches(['<', '>', '(', ')', '[', ']', '"', '\'', ',', ';', ':', '.']);
    Flavor::of(word).is_some()
        || word.contains("://")
        || word.starts_with("www.")
        || is_address(word)
        || is_versioned(word)
        || is_path(word)
        || is_file_name(word)
        || is_hash(word)
        || is_code(word)
}

/// `name@example.com`, also as in `git@example.com:some/path`.
fn is_address(word: &str) -> bool {
    let word = word.strip_prefix("mailto:").unwrap_or(word);
    let Some((name, rest)) = word.split_once('@') else {
        return false;
    };
    let host = rest.split([':', '/', '?']).next().unwrap_or_default();
    let is_name = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    let is_host = |c: char| c.is_alphanumeric() || ".-".contains(c);
    !name.is_empty()
        && name.chars().all(is_name)
        && host.chars().all(is_host)
        && host.rsplit_once('.').is_some_and(|(domain, top)| {
            !domain.is_empty() && top.chars().count() >= 2 && top.chars().all(char::is_alphabetic)
        })
}

/// `package@1.2.3` and `package@v2`, or `name@192.168.1.10`.
fn is_versioned(word: &str) -> bool {
    let Some((name, version)) = word.rsplit_once('@') else {
        return false;
    };
    let version = version.split([':', '/']).next().unwrap_or_default();
    let number = version.strip_prefix('v').unwrap_or(version);
    let first = number.split('.').next().unwrap_or_default();
    !name.is_empty()
        && is_compound(name)
        && !first.is_empty()
        && first.bytes().all(|b| b.is_ascii_digit())
        // "Welcome@2026" can well be a password.
        && (number.contains('.') || number != version)
        && number
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
}

/// One that starts at a known place. Others are told by their words, or by
/// the file name they end with.
fn is_path(word: &str) -> bool {
    let after_drive = word
        .strip_prefix(|c: char| c.is_ascii_alphabetic())
        .and_then(|rest| rest.strip_prefix(':'));
    ["/", "~/", "./", "../", "\\\\"]
        .iter()
        .any(|start| word.starts_with(start))
        || after_drive.is_some_and(|rest| rest.starts_with(['/', '\\']))
}

fn is_file_name(word: &str) -> bool {
    // Any folders, as in "src/**/a.ts".
    let word = word.replace("**/", "");
    let Some((stem, extension)) = word.rsplit_once('.') else {
        return false;
    };
    let kinds = Classes::of(extension);
    !stem.is_empty()
        && stem
            .chars()
            .all(|c| c.is_alphanumeric() || "._-()+~@/\\".contains(c))
        && (1..=5).contains(&extension.len())
        && extension.chars().all(|c| c.is_ascii_alphanumeric())
        && kinds.upper != kinds.lower
        // "mp4" and "7z", but not "w0rd".
        && (!kinds.digit || extension.len() <= 3)
}

fn is_hex(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Hex numbers, UUIDs and checksums.
fn is_hash(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    let digits: String = lower
        .strip_prefix("0x")
        .unwrap_or(&lower)
        .chars()
        .filter(|c| !"-:{}".contains(*c))
        .collect();
    ["sha1", "sha256", "sha384", "sha512", "md5"]
        .iter()
        .filter_map(|name| lower.strip_prefix(name))
        .any(|rest| rest.starts_with(['-', ':']))
        || is_hex(&digits)
        || lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|part| part.len() >= MIN_RANDOM_CHARS && is_hex(part))
        || lower.as_bytes().windows(36).any(is_uuid)
}

fn is_uuid(bytes: &[u8]) -> bool {
    bytes.iter().enumerate().all(|(i, b)| match i {
        8 | 13 | 18 | 23 => *b == b'-',
        _ => b.is_ascii_hexdigit(),
    })
}

/// A bracket that is closed again, or an operator of two characters.
fn is_code(word: &str) -> bool {
    let closes = |open, close| {
        word.split_once(open)
            .is_some_and(|(_, rest): (_, &str)| rest.contains::<char>(close))
    };
    closes('(', ')')
        || closes('[', ']')
        || closes('{', '}')
        || ["=>", "->", "==", "!=", "&&", "||", "::", "</"]
            .iter()
            .any(|operator| word.contains(operator))
}

/// Plain words and numbers with something between them: "24-Dec-2026",
/// "@iPhone-15", "Version=2.0", "Hello%20World", "R&D-Team2026".
fn is_compound(word: &str) -> bool {
    let word = word.strip_prefix(['@', '#', '$', '^', '~']).unwrap_or(word);
    // The start of a web address's query.
    let word = word
        .strip_prefix('?')
        .filter(|rest| rest.contains('='))
        .unwrap_or(word);
    let encoded = word
        .split('%')
        .skip(1)
        .all(|rest| rest.bytes().take(2).filter(u8::is_ascii_hexdigit).count() == 2);
    let joins = |c: char| JOINS.contains(c) || (encoded && c == '%');
    // These join only what stands on both sides: "Summer2026?" is no name.
    let is_between = |at: usize| {
        word[..at].ends_with(char::is_alphanumeric)
            && word[at + 1..].starts_with(char::is_alphanumeric)
    };
    word.char_indices().all(|(at, c)| {
        !c.is_ascii_punctuation() || joins(c) || ("&%?*".contains(c) && is_between(at))
    }) && word.split(|c: char| !c.is_alphanumeric()).all(is_plain)
}

/// Letters and digits that change at most once. After digits, a new word
/// ("OAuth2Client") or one last letter ("Vec2f") does not count.
fn is_plain(part: &str) -> bool {
    let chars: Vec<char> = part.chars().collect();
    let changes = chars
        .windows(2)
        .enumerate()
        .filter(|(at, two)| {
            let goes_on =
                two[0].is_ascii_digit() && (two[1].is_uppercase() || at + 2 == chars.len());
            two[0].is_ascii_digit() != two[1].is_ascii_digit() && !goes_on
        })
        .count();
    changes <= 1
}

/// The kind macOS and iOS suggest: three groups of six with one capital and
/// one digit.
fn is_apple_password(word: &str) -> bool {
    let groups: Vec<&str> = word.split('-').collect();
    let count = |is: fn(&u8) -> bool| word.bytes().filter(is).count();
    groups.len() == 3
        && groups
            .iter()
            .all(|g| g.len() == 6 && g.bytes().all(|b| b.is_ascii_alphanumeric()))
        && count(u8::is_ascii_uppercase) == 1
        && count(u8::is_ascii_digit) == 1
}

/// The most frequent pairs of letters in English. Names and words are full
/// of them, random letters are not (about one pair in eleven).
const FREQUENT_PAIRS: &[u8] = b"thheineranreonatenndtiesorteofedisitalarsttontngsehaasouiolevecome\
dehirironiceneearacelichllbemasiomur";

fn is_frequent(a: u8, b: u8) -> bool {
    let pair = [a.to_ascii_lowercase(), b.to_ascii_lowercase()];
    FREQUENT_PAIRS.as_chunks::<2>().0.contains(&pair)
}

/// Letters and digits that change often between kinds and make no words.
/// The numbers were chosen by trying random tokens (about 9 in 10 with
/// letters of both cases and digits are found) and names from real code.
fn looks_random(word: &str, classes: &Classes) -> bool {
    if !word.is_ascii() || classes.alphanumeric() < 2 {
        return false;
    }
    let is_strong = |b: u8| b.is_ascii_punctuation() && !JOINS.contains(char::from(b));
    let (mut switches, mut pairs, mut frequent) = (0, 0, 0);
    for two in word.as_bytes().windows(2) {
        let (a, b) = (two[0], two[1]);
        if a.is_ascii_alphabetic() && b.is_ascii_alphabetic() {
            pairs += 1;
            frequent += usize::from(is_frequent(a, b));
            // A capital before a small letter starts a word.
            switches += usize::from(a.is_ascii_lowercase() && b.is_ascii_uppercase());
        } else if a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric() {
            switches += usize::from(a.is_ascii_digit() != b.is_ascii_digit());
        } else {
            switches += usize::from(is_strong(a) != is_strong(b));
        }
    }
    let strong = word.bytes().filter(|&b| is_strong(b)).count();
    let longest = word
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::len)
        .max()
        .unwrap_or(0);
    // Short parts are more likely a product or serial number.
    (longest >= 10 || (strong >= 2 && !is_compound(word)))
        && switches * 4 >= word.len()
        && frequent * 4 <= pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(expected: bool, texts: &[&str]) {
        let wrong: Vec<_> = texts.iter().filter(|t| is_secret(t) != expected).collect();
        assert!(wrong.is_empty(), "should be {expected}: {wrong:#?}");
    }

    /// Made-up keys, put together here so that no scanner takes this file for
    /// a leak.
    fn keys() -> Vec<String> {
        let body = "q7Zt2LmX9vRb4KcW8nYd3HsF6gJp1TaE5uQo";
        vec![
            format!("ghp_{body}"),
            format!("github_pat_{body}_{body}"),
            format!("sk_live_{}", &body[..24]),
            format!("AKIA{}", "Q7ZT2LMX5VRB4KCW"),
            format!("sk-ant-api03-{body}"),
            format!("sk-{body}"),
            format!("AIza{}", &body[..35]),
            format!("SG.{}.{body}", &body[..22]),
            format!("ya29.{body}"),
            format!("xoxb-123456789012-{}", &body[..24]),
            format!("eyJ{}.eyJ{body}.{body}", &body[..20]),
        ]
    }

    #[test]
    fn known_keys_are_secrets_also_in_a_snippet() {
        for key in keys() {
            all(
                true,
                &[
                    &key,
                    &format!(" {key}\n"),
                    &format!("PORT=80\nAPI_KEY=\"{key}\"\n"),
                    &format!("curl -H 'Authorization: Bearer {key}'"),
                ],
            );
            assert!(!is_secret(&format!("{} {key}", "word ".repeat(1_000))));
        }
        let placeholder = format!("ghp_{}", "x".repeat(36));
        all(
            false,
            &[
                &placeholder,
                "Keys start with ghp_, sk_live_ or AKIA.",
                "npm_config_user_agent and task-sk-loader",
                "sk-fading-circle sk-circle-with-a-very-long-class-name",
            ],
        );
    }

    #[test]
    fn private_key_blocks_are_secrets_at_any_length() {
        for kind in ["", "RSA ", "OPENSSH ", "ENCRYPTED "] {
            let begin = format!("-----BEGIN {kind}PRIVATE KEY-----");
            let long = format!("notes\n{begin}\n{}", "MIIEvQIBADANBg\n".repeat(1_000));
            all(true, &[&format!("{begin}\nMIIEvQ"), &long]);
        }
        all(true, &["-----BEGIN PGP PRIVATE KEY BLOCK-----\n\nlQ"]);
        all(
            false,
            &[
                "-----BEGIN PUBLIC KEY-----\nMIIBIjANBg\n-----END PUBLIC KEY-----",
                "-----BEGIN CERTIFICATE-----\nMIIBIjANBg",
                "Never share your PRIVATE KEY.",
                "-----BEGIN PRIVATE KEY-----",
                "-----BEGIN PRIVATE KEY-----\n...\n-----END PRIVATE KEY-----",
                "The file starts with -----BEGIN RSA PRIVATE KEY----- and\nends with END.",
                "if text.contains(\"-----BEGIN PRIVATE KEY-----\") {\n    doThing();\n}",
                "const HEAD = \"-----BEGIN PRIVATE KEY-----\\n\";\nconst next = readFile();",
            ],
        );
        let line = "q7Zt2LmX9vRb4KcW8nYd3HsF6gJp1TaE5uQo+/q7Zt2LmX9vRb4KcW8nYd3HsF6g";
        let begin = "-----BEGIN RSA PRIVATE KEY-----";
        let pgp = "-----BEGIN PGP PRIVATE KEY BLOCK-----";
        all(
            true,
            &[
                &format!(
                    "{begin}\r\nProc-Type: 4,ENCRYPTED\r\nDEK-Info: AES-256-CBC,AB12\r\n\r\n{line}"
                ),
                &format!("{pgp}\nVersion: GnuPG v2\nComment: made for a test\n\n{line}\n=aB3d"),
                &format!("KEY=\"{begin}\\n{line}\\n-----END RSA PRIVATE KEY-----\""),
                &format!("\"{begin}\\n\" +\n  \"{line}\\n\" +"),
                &format!("{begin} {line} {line}"),
            ],
        );
    }

    #[test]
    fn card_numbers_need_an_issuer_and_the_right_check_digit() {
        all(
            true,
            &[
                "4111 1111 1111 1111",
                "4111-1111-1111-1111\n",
                "5555555555554444",
                "2223003122003222",
                "3782 822463 10005",
                "6011111111111117",
                "3530111333300000",
                "30569309025904",
            ],
        );
        all(
            false,
            &[
                "4111 1111 1111 1112",
                "1111 1111 1111 1117",
                "4111 1111",
                "411111111111111111111",
                "Card 4111 1111 1111 1111",
                "4111,1111,1111,1111",
                "1766966400000",
                // Barcodes, with a right check digit.
                "4000000000006",
                "5018000000007",
            ],
        );
    }

    #[test]
    fn mixed_words_are_passwords() {
        all(
            true,
            &[
                "Passw0rd!",
                "Tr0ub4dor&3",
                "xK9$mQ2!vL",
                "Summer2026!",
                " aB3-xY9kL2 ",
                "Grüße123!",
                // As macOS suggests them.
                "xykfaD-1gemja-widhaw",
            ],
        );
        all(
            false,
            &[
                "aB3$xY9",
                "password",
                "Password1",
                "password1!",
                "PASSWORD1!",
                "correct-horse-battery-staple",
            ],
        );
    }

    #[test]
    fn long_random_words_are_passwords() {
        all(
            true,
            &[
                "q7Zt2LmX9vRb4KcW",
                "k3j5h2l9x8q1z7m4",
                "JBSWY3DPEHPK3PXP",
                "V1StGXR8_Z5jdHi6B-myT",
                "wJ7lrXUtnF9MI/K7MDxNG/bPxRf2CYzQ8pLkW3vT",
                "xKq$vLm!pRt&wZb#nHj",
            ],
        );
        all(
            false,
            &[
                "q7Zt2LmX9vRb4Kc",
                "internationalization",
                "getUserAccountById2",
                "iPhone15ProMax256GB",
                "utf8mb4_unicode_520_ci",
                "MTLPixelFormatRGBA8Unorm",
                "8GB-DDR5-6000MHz-CL30",
                "1Z999AA10123456784",
                "GB29NWBK60161331926819",
                "my-blog-post-2026-12-29",
            ],
        );
    }

    #[test]
    fn ordinary_words_are_no_secrets() {
        all(
            false,
            &[
                "",
                "https://example.com/a/B2?token=q7Zt2LmX9vRb4KcW",
                "postgres://localhost:5432/My_Db1",
                "www.Example-1.com/Path",
                "First.Last2@example.com",
                "<First.Last2@example.com>,",
                "git@github.com:Some/Repo2.git",
                "/Users/me/Projects/App_2/q7Zt2LmX9vRb4KcW",
                "~/Library/App-2",
                "C:\\Users\\Me\\App_2",
                "src/components/Button2.tsx",
                "feature/ABC-123-fix",
                "IMG_1234.jpg",
                "Screen-Recording_2026.mp4",
                "550e8400-e29b-41d4-a716-446655440000",
                "{550E8400-e29b-41d4-a716-446655440000}",
                "user_550e8400-e29b-41d4-a716-446655440000",
                "9581c6e6e21fd50da7565f943d91d41c5aa00b17",
                "0x9581C6e6e21fd50da7565f943d91d41c5aa00b17",
                "nginx@sha256:9581c6e6e21fd50da7565f943d91d41c",
                "sha256-q7Zt2LmX9vRb4KcW8nYd3HsF6gJp1TaE5uQo=",
                "#F5B942",
                "rgb(245,185,66)",
                "+49(151)23456789",
                "+4915123456789",
                "2026-12-29",
                "24-Dec-2026",
                "2026-12-29T10:15:30.123Z",
                "iPhone-15-Pro",
                "React-18.2.0-Beta1",
                "@Company2026_News",
                "#Release2026-Notes",
                "Hello%20World",
                "Array<Int32>",
                "getItems2(Foo)",
                "std::Vec2",
                "$1,234.56",
                "OAuth2Client.Builder",
                "my_Base64Encode",
                "java.util.Base64Encoder",
                "get_Vec2f",
                "R&D-Team2026",
                "AT&T-Plan5G",
                "Top10%Users",
                "foo?Bar=1",
                "Admin@192.168.1.10",
                "Python@3.12",
                "Swatinem/rust-cache@v2",
                "R&D-Plan2026.pdf",
                "src/**/Button2.tsx",
                "`ItemV2`",
                "?Page=2&Size=10",
                "?Page=2&Size=10&Sort=B3&Q=x",
                "在iPhone15上安装App,版本2!",
            ],
        );
    }

    #[test]
    fn prose_is_no_secret() {
        all(
            false,
            &[
                "The password is Passw0rd! for now",
                "Tr0ub4dor&3 was a famous example.",
                "Please call +49 151 23456789",
                "两个字 Passw0rd!",
            ],
        );
        assert!(!is_secret(&"word ".repeat(200_000)));
    }
}
