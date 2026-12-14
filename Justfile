# Recipes for ratatheme. Run them inside the dev shell (direnv / nix develop),
# which carries the pinned toolchain. `just --list` lists them.

# Open the editor on the theme store (options pass through: --store, --config)
run *ARGS:
    cargo run -- {{ ARGS }}

# Sync themes to their targets (`just sync "Antarctic Night" --target neovim`)
sync *ARGS:
    cargo run -- sync {{ ARGS }}

# Every gate a change passes before it is committed
check: test clippy fmt-check doc-check

# Run the tests
test:
    cargo test

# Clippy over every target, warnings denied
clippy:
    cargo clippy --all-targets -- -D warnings

# Format the Rust, TOML and Nix sources
fmt:
    cargo fmt --all
    RUST_LOG=warn taplo fmt $(git ls-files '*.toml')
    nixfmt $(git ls-files '*.nix')

# Check formatting without writing
fmt-check:
    cargo fmt --all --check
    RUST_LOG=warn taplo fmt --check $(git ls-files '*.toml')
    nixfmt --check $(git ls-files '*.nix')

# Fail on any rustdoc warning
doc-check:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items

# The package as Nix builds it, with its tests
build:
    nix build
