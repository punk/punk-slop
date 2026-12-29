# punk-slop

Rust-based slop rewrite of the [punk](https://github.com/punk/punk) project.

## Usage

```sh
cargo run -- anchor check   # validate baseline/anchor.zon, list open fields
cargo test
```

Exit status of `anchor check`: 0 complete, 1 open fields, 2 error. The committed
anchor still has open fields, so 1 is expected.

A filled field must also make sense, otherwise the status is 2:

- `*.sha256` and `verifier.cosign_sha256`: 64 hex digits.
- `image.digest` and `installed.booted_digest`: `sha256:` and 64 lowercase hex
  digits, and the two must be equal.
- `verified_on` and `installed.checked_on`: a date as `YYYY-MM-DD`.

## Ported so far

| punk                  | here                                        |
|-----------------------|---------------------------------------------|
| `build.zig{,.zon}`    | `Cargo.toml`                                |
| `baseline/anchor.zon` | copied, plus a parser and checker in `src/` |
| `LICENSE`             | copied                                      |

No third-party dependencies.

## License

AGPL-3.0-or-later, see `LICENSE`.
