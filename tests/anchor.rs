use punk::anchor::check;
use punk::zon::{Value, parse};

const ANCHOR: &str = include_str!("../baseline/anchor.zon");

#[test]
fn committed_anchor_is_valid_but_incomplete() {
    let open = check(ANCHOR).unwrap();
    assert_eq!(open.len(), 17);
    assert!(open.contains(&"image.digest"));
    assert!(!open.contains(&"hardware.secure_boot"));
}

#[test]
fn rejects_broken_anchors() {
    for (from, to) in [
        (".schema = 1", ".schema = 2"),
        (".role = .interim,", ""),
        (".role = .interim", ".role = \"interim\""),
        (".digest = null", ".digset = null"),
        (".key = .{", ".@\"key.path\" = null, .key = .{"),
    ] {
        let broken = ANCHOR.replacen(from, to, 1);
        assert_ne!(broken, ANCHOR, "{from}");
        assert!(check(&broken).is_err(), "{from} -> {to}");
    }
}

#[test]
fn blank_strings_are_open() {
    for (from, to, field) in [
        (".digest = null", ".digest = \"\"", "image.digest"),
        (".host = \"laptop\"", ".host = \" \"", "verifier.host"),
    ] {
        let blank = ANCHOR.replacen(from, to, 1);
        assert_ne!(blank, ANCHOR, "{from}");
        assert!(check(&blank).unwrap().contains(&field), "{from} -> {to}");
    }
}

/// The committed anchor with one field, written as `.name = null`, filled in.
/// `nth` picks among fields that share a name.
fn fill(source: &str, name: &str, nth: usize, value: &str) -> String {
    let null = format!(".{name} = null");
    let (at, _) = source.match_indices(&null).nth(nth).expect("no such field");
    let mut out = source.to_owned();
    out.replace_range(at..at + null.len(), &format!(".{name} = \"{value}\""));
    out
}

#[test]
fn accepts_well_formed_values() {
    let hex = "0123456789abcdef".repeat(4);
    let digest = format!("sha256:{hex}");
    let mut anchor = ANCHOR.to_owned();
    for (name, nth, value) in [
        ("verified_on", 0, "2028-02-29"),
        ("digest", 0, digest.as_str()),
        // `image.key.sha256`, then `medium.sha256`.
        ("sha256", 0, hex.as_str()),
        ("sha256", 0, &hex.to_uppercase()),
        ("cosign_sha256", 0, &hex),
        ("booted_digest", 0, &digest),
        ("checked_on", 0, "2000-02-29"),
    ] {
        anchor = fill(&anchor, name, nth, value);
    }
    assert_eq!(check(&anchor).unwrap().len(), 10);
}

#[test]
fn rejects_malformed_values() {
    let hex = "a".repeat(64);
    for (name, value) in [
        ("sha256", "abc"),
        ("sha256", &hex[1..]),
        ("sha256", &format!("{hex}a")),
        ("sha256", &format!("sha256:{hex}")),
        ("sha256", &format!("{}g", &hex[1..])),
        ("cosign_sha256", " x "),
        ("digest", &hex),
        ("digest", &format!("sha256:{}", hex.to_uppercase())),
        ("booted_digest", "latest"),
        ("verified_on", "29.12.2026"),
        ("verified_on", "2026-13-01"),
        ("verified_on", "2026-04-31"),
        ("verified_on", "2026-02-29"),
        ("verified_on", "1900-02-29"),
        ("verified_on", "2026-01-00"),
        ("verified_on", "+026-01-01"),
        ("checked_on", "2026-1-1"),
        ("checked_on", "2026-01-0\u{661}"),
    ] {
        let error = check(&fill(ANCHOR, name, 0, value)).unwrap_err();
        assert!(error.contains(" must be "), "{name} = {value}: {error}");
    }
}

#[test]
fn booted_image_must_be_the_verified_one() {
    let verified = format!("sha256:{}", "a".repeat(64));
    let other = format!("sha256:{}", "b".repeat(64));
    let anchor = fill(ANCHOR, "digest", 0, &verified);
    let error = check(&fill(&anchor, "booted_digest", 0, &other)).unwrap_err();
    assert!(error.contains("does not match"), "{error}");
    // With either side still open there is nothing to compare.
    check(&anchor).unwrap();
    check(&fill(ANCHOR, "booted_digest", 0, &other)).unwrap();
}

#[test]
fn parses_values() {
    let value = parse(r#".{ .@"a b" = 0x1_f, .c = .{ "x\n\u{e9}", -2 } } // end"#).unwrap();
    let tuple = Value::Tuple(vec![Value::String("x\né".into()), Value::Int(-2)]);
    assert_eq!(
        value,
        Value::Struct(vec![("a b".into(), Value::Int(31)), ("c".into(), tuple)])
    );
}

#[test]
fn accepts_comments_and_whitespace() {
    for source in ["//// rule\n1", "\t1\r\n", "1 // crlf\r\n", "1 // \u{e9}"] {
        assert_eq!(parse(source), Ok(Value::Int(1)), "{source:?}");
    }
}

#[test]
fn accepts_quoted_keywords() {
    assert_eq!(parse(".@\"test\""), Ok(Value::Enum("test".into())));
}

#[test]
fn rejects_bad_input() {
    let deep = ".{".repeat(100_000);
    for source in [
        "",
        ".{",
        ".{ .a = 1 .b = 2 }",
        ".{ .a = 1, .a = 2 }",
        ".{ 1, .a = 2 }",
        "1.5",
        "1__0",
        "\"open",
        "1 2",
        "007",
        "-0",
        ".test",
        ".{ .const = 1 }",
        ".@\"\"",
        ".{ .@\"\\u{0}\" = 1 }",
        "\u{a0}1",
        "\u{c}1",
        "/// doc\n1",
        "//! doc\n1",
        "1 // a\tb",
        "1 // a\r",
        &deep,
    ] {
        assert!(parse(source).is_err(), "{source:.20}");
    }
    assert_eq!(parse(".{\n\n?").unwrap_err().line, 3);
}
