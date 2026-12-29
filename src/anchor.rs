//! The trust anchor, `baseline/anchor.zon`.

use crate::zon::{self, Value};

/// Every field of schema 1. A dot separates a struct from its field.
const FIELDS: &[(&str, Kind)] = &[
    ("schema", Kind::Int),
    ("role", Kind::Enum),
    ("verified_on", Kind::OptString),
    ("hardware.model", Kind::String),
    ("hardware.firmware", Kind::String),
    ("hardware.secure_boot", Kind::Bool),
    ("image.signature_verified", Kind::Check),
    ("image.ref", Kind::OptString),
    ("image.digest", Kind::OptString),
    ("image.key.path", Kind::OptString),
    ("image.key.origin", Kind::OptString),
    ("image.key.sha256", Kind::OptString),
    ("medium.file", Kind::OptString),
    ("medium.source_url", Kind::OptString),
    ("medium.sha256", Kind::OptString),
    ("medium.signature_verified", Kind::Check),
    ("medium.checksum_verified", Kind::Check),
    ("verifier.host", Kind::String),
    ("verifier.os", Kind::String),
    ("verifier.cosign_sha256", Kind::OptString),
    ("verifier.cosign_version", Kind::OptString),
    ("verifier.cosign_origin", Kind::OptString),
    ("installed.booted_digest", Kind::OptString),
    ("installed.checked_on", Kind::OptString),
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
    Strings,
}

/// Validates the anchor and returns the fields that are still open.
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
            | (Kind::OptString, Value::String(_) | Value::Null) => true,
            (Kind::Strings, Value::Tuple(items)) => {
                items.iter().all(|i| matches!(i, Value::String(_)))
            }
            (Kind::Strings, Value::Struct(fields)) => fields.is_empty(),
            _ => false,
        };
        if !valid {
            return Err(format!("wrong type for `{path}`"));
        }
        let unfilled = match (kind, value) {
            (Kind::Check, Value::Bool(false)) | (Kind::OptString, Value::Null) => true,
            (Kind::String | Kind::OptString, Value::String(s)) => s.trim().is_empty(),
            _ => false,
        };
        if unfilled {
            open.push(path);
        }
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
