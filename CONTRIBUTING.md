# contributing

keep changes small and focused. follow [AGENTS.md](AGENTS.md).

before opening a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

add tests for behaviour changes. bug fixes need a regression test. do not
claim checks passed unless you ran them. disclose material ai assistance.

this project follows the [code of conduct](CODE_OF_CONDUCT.md). please read it before participating.
