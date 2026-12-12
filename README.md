# Xi Trader

Independent trading and execution platform built on a locally vendored NautilusTrader foundation. Not affiliated with or endorsed by Nautech Systems Pty Ltd.

M0 is a development baseline, not a live-trading release. The original reference source is retained unchanged in vendor/nautilus; Xi-owned Rust crates and Python facades live in xi/, a separate workspace to preserve Cargo workspace inheritance. See upstream/PIN.json and docs/ARCHITECTURE.md.

## Development

Rust 1.100.1; Python 3.13–3.15. Third-party dependencies and build tools require a cache or registry access. The reference engine itself is built locally.

    cargo test --manifest-path xi/Cargo.toml --workspace --locked
    bash scripts/build-local-wheels.bash /absolute/path/to/wheelhouse

Install the two locally built wheels into a clean environment with pip --no-index --find-links /absolute/path/to/wheelhouse xi-trader==0.1.0. Do not publish the locally built reference wheel as an official upstream release.

Full CI runs on main or explicit milestone acceptance. Ordinary development commits do not trigger full CI. Preserve milestone-only squash merges.

## License

LGPL-3.0-only baseline; original copyright and licensing notices in vendor/nautilus are preserved. Public binary distribution and complete relinking/rebuild compliance are deferred to packaging/release acceptance.
