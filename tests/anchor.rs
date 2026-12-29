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
