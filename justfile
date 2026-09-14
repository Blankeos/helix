# Install the fold fork to ~/.cargo/bin/hx
install:
    HELIX_DISABLE_AUTO_GRAMMAR_BUILD=1 cargo install --path helix-term --locked --force

# Fetch + build tree-sitter grammars (excludes spade via ~/.config/helix/languages.toml)
grammars:
    HELIX_DISABLE_AUTO_GRAMMAR_BUILD=1 cargo run -p helix-loader --bin build-grammars --release -- all

# Release build without installing
build:
    HELIX_DISABLE_AUTO_GRAMMAR_BUILD=1 cargo build -p helix-term --release
