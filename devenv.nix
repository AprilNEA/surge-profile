{ pkgs, lib, config, inputs, ... }:

{
  # https://devenv.sh/basics/
  name = "surge-profile";

  # https://devenv.sh/languages/
  # Stable Rust toolchain via fenix (already cached in this machine's nix store).
  languages.rust = {
    enable = true;
    channel = "stable";
    components = [ "rustc" "cargo" "clippy" "rustfmt" "rust-analyzer" "rust-src" ];
  };

  # https://devenv.sh/packages/
  # Extra tooling referenced by PLAN.md (testing / linting / publishing helpers).
  packages = with pkgs; [
    cargo-nextest
    cargo-deny
    taplo # TOML formatter/linter for Cargo.toml
  ];

  # https://devenv.sh/scripts/
  scripts.check.exec = ''
    set -euo pipefail
    cargo fmt --all -- --check
    cargo clippy --all-targets --all-features -- -D warnings
    cargo test --all-features
  '';

  # https://devenv.sh/basics/
  enterShell = ''
    echo "surge-profile dev shell"
    cargo --version
    rustc --version
  '';

  # https://devenv.sh/tests/
  enterTest = ''
    cargo test --all-features
  '';

  # See full reference at https://devenv.sh/reference/options/
}
