# punk-slop

Rust-based slop rewrite of the [punk](https://github.com/punk/punk) project.

## Usage

```sh
cargo run -- anchor check   # validate baseline/anchor.zon, list open fields
cargo test
```

Exit status of `anchor check`: 0 complete, 1 open fields, 2 error. The committed
anchor still has open fields, so 1 is expected.

## Ported so far

| punk                  | here                                        |
|-----------------------|---------------------------------------------|
| `build.zig{,.zon}`    | `Cargo.toml`                                |
| `baseline/anchor.zon` | copied, plus a parser and checker in `src/` |
| `LICENSE`             | copied                                      |

No third-party dependencies.

## License

AGPL-3.0-or-later, see `LICENSE`.
