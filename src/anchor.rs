//! The trust anchor, `baseline/anchor.zon`.

use crate::zon::{self, Value};

/// Every field of schema 1. A dot separates a struct from its field.
const FIELDS: &[(&str, Kind)] = &[
    ("schema", Kind::Int),
    ("role", Kind::Enum),
    ("verified_on", Kind::Date),
    ("hardware.model", Kind::String),
    ("hardware.firmware", Kind::String),
    ("hardware.secure_boot", Kind::Bool),
    ("image.signature_verified", Kind::Check),
    ("image.ref", Kind::OptString),
    ("image.digest", Kind::Digest),
    ("image.key.path", Kind::OptString),
    ("image.key.origin", Kind::OptString),
    ("image.key.sha256", Kind::Sha256),
    ("medium.file", Kind::OptString),
    ("medium.source_url", Kind::OptString),
    ("medium.sha256", Kind::Sha256),
    ("medium.signature_verified", Kind::Check),
    ("medium.checksum_verified", Kind::Check),
    ("verifier.host", Kind::String),
    ("verifier.os", Kind::String),
    ("verifier.cosign_sha256", Kind::Sha256),
    ("verifier.cosign_version", Kind::OptString),
    ("verifier.cosign_origin", Kind::OptString),
    ("installed.booted_digest", Kind::Digest),
    ("installed.checked_on", Kind::Date),
    ("updates.automatic", Kind::Bool),
    ("updates.accept_new_digest", Kind::Enum),
    ("assumed", Kind::Strings),
    ("not_covered", Kind::Strings),
];

#[derive(Clone, Copy)]
enum Kind {
    Int,
    Bool,
    /// A verification step; `false` means it is still open.
    Check,
    Enum,
    /// A blank string means it is still open.
    String,
    /// `null` or a blank string means it is still open.
    OptString,
    /// An `OptString` holding 64 hex digits.
    Sha256,
    /// An `OptString` holding `sha256:` and 64 lowercase hex digits.
    Digest,
    /// An `OptString` holding a date as `YYYY-MM-DD`.
    Date,
    Strings,
}

impl Kind {
    /// What a filled string must look like, if `s` does not.
    fn expected(self, s: &str) -> Option<&'static str> {
        let (valid, expected) = match self {
            Kind::Sha256 => (is_sha256(s), "64 hex digits"),
            Kind::Digest => (
                s.strip_prefix("sha256:").is_some_and(|hex| {
                    is_sha256(hex) && !hex.bytes().any(|b| b.is_ascii_uppercase())
                }),
                "`sha256:` and 64 lowercase hex digits",
            ),
            Kind::Date => (is_date(s), "a date as YYYY-MM-DD"),
            _ => return None,
        };
        (!valid).then_some(expected)
    }
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A day that exists in the Gregorian calendar.
fn is_date(s: &str) -> bool {
    let shape = s.len() == 10
        && s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    if !shape {
        return false;
    }
    let number = |from: usize, to: usize| s[from..to].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0, 4), number(5, 7), number(8, 10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// Validates the anchor and returns the fields that are still open.
///
/// A malformed hash, digest or date is an error, and so is a booted image that
/// is not the verified one.
pub fn check(source: &str) -> Result<Vec<&'static str>, String> {
    let root = zon::parse(source).map_err(|e| e.to_string())?;
    match lookup(&root, "schema") {
        Some(Value::Int(1)) => {}
        _ => return Err("unsupported or missing `schema`".into()),
    }
    reject_unknown(&root, "")?;

    let mut open = Vec::new();
    for &(path, kind) in FIELDS {
        let value = lookup(&root, path).ok_or_else(|| format!("missing field `{path}`"))?;
        let valid = match (kind, value) {
            (Kind::Int, Value::Int(_))
            | (Kind::Bool | Kind::Check, Value::Bool(_))
            | (Kind::Enum, Value::Enum(_))
            | (Kind::String, Value::String(_))
            | (
                Kind::OptString | Kind::Sha256 | Kind::Digest | Kind::Date,
                Value::String(_) | Value::Null,
            ) => true,
            (Kind::Strings, Value::Tuple(items)) => {
                items.iter().all(|i| matches!(i, Value::String(_)))
            }
            (Kind::Strings, Value::Struct(fields)) => fields.is_empty(),
            _ => false,
        };
        if !valid {
            return Err(format!("wrong type for `{path}`"));
        }
        // `Null` has passed the type check, so this kind may be null.
        let unfilled = match value {
            Value::Bool(false) => matches!(kind, Kind::Check),
            Value::Null => true,
            Value::String(s) => s.trim().is_empty(),
            _ => false,
        };
        if unfilled {
            open.push(path);
        } else if let Value::String(s) = value
            && let Some(expected) = kind.expected(s)
        {
            return Err(format!("`{path}` must be {expected}"));
        }
    }

    let booted = "installed.booted_digest";
    let verified = "image.digest";
    if !open.contains(&booted)
        && !open.contains(&verified)
        && lookup(&root, booted) != lookup(&root, verified)
    {
        return Err(format!("`{booted}` does not match `{verified}`"));
    }
    Ok(open)
}

fn lookup<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(root, |value, name| match value {
        Value::Struct(fields) => fields.iter().find(|(n, _)| n == name).map(|(_, v)| v),
        _ => None,
    })
}

/// A typo in a field name must not pass silently.
fn reject_unknown(value: &Value, prefix: &str) -> Result<(), String> {
    let Value::Struct(fields) = value else {
        return Err(format!(
            "`{}` must be a struct",
            prefix.trim_end_matches('.')
        ));
    };
    for (name, child) in fields {
        let path = format!("{prefix}{name}");
        // A quoted name such as `@"key.path"` must not pose as a nested field.
        let dotted = name.contains('.');
        if !dotted && FIELDS.iter().any(|&(known, _)| known == path) {
            continue;
        }
        let parent = format!("{path}.");
        if dotted || !FIELDS.iter().any(|(known, _)| known.starts_with(&parent)) {
            return Err(format!("unknown field `{path}`"));
        }
        reject_unknown(child, &parent)?;
    }
    Ok(())
}
