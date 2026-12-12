# Xi Trader — vendored foundation decision

Supersedes the full-source rename approach. Preserve the previous implementation branch m0/identity-completion as historical evidence. The active milestone branch is m0/vendored-foundation. Do not merge before milestone completion.

The user-supplied archive nautilus_trader-develop.zip contains 5,895 source files including symlinks and executable modes. Archive comment: 163e3df71ddc28b79b516b57b68e852bf09eb025. Archive SHA-256: d021f1da73399a3972458a4eb7a9525cf6094faee755f7d0a0a3fa5414ec6f59. Canonical source-tree SHA-256 (sorted path, Git mode, content SHA-256 tuples): cbe4c105b48f47935d9863340da523184252e3ab37a8a3f968fd2f1f71ca5503. Rust workspace 0.70.0; Python 2.0.0rc11. The archive commit label is not independently verified.

Keep the complete reference source in vendor/nautilus, not a submodule or a remote-only dependency. Keep original names, tests, copyrights, licensing, and persistence/protocol identifiers. A remote bootstrap is permitted only if its archive content matches the locally computed fingerprint exactly. Failure leaves the previous source unchanged. Future builds and upgrades must work from the local pinned source; external third-party dependencies and toolchains need their own caches.

Xi-owned Rust crates should prefer re-exports, aliases and static composition; only introduce wrappers where behavior or abstraction requires them. No per-event translation, allocation or IPC merely for branding. Verify identity and benchmark overhead. The staged xi/ workspace is temporary; after validation remove the superseded renamed root engine and promote the Xi workspace. Never maintain two competing engines.

Python initially prototypes native object re-exports using a wheel built from the vendored source; its local installation must be provenance-pinned and must not fall back to an upstream registry release. Final combined wheel/install layout, coexistence policy and reproducible rebuild/relink materials require separate acceptance. Do not publish upstream-named modified packages. Keep LGPL obligations and third-party licensing evidence.

Do not enforce zero upstream name occurrences. Functional independence, source fidelity, original behavior and reproducible upstream replacement are the acceptance objectives. Store any necessary changes to vendor as explicit patches. Retain the future strategy portability roadmap; no migration tool implementation in M0.

M0 remains highest priority. Local prototype verified all 5,895 file entries, manifest/Python syntax, and three negative checks (empty tree, wrong archive, overwrite rejection). Neither native compilation nor Python native facade tests have passed yet. Local prototype archive: xi-trader-m0-vendored-foundation-prototype.tar.gz. The GitHub bootstrap is separate and must be independently verified. Full CI only at milestone boundary or explicit milestone acceptance; no intermediate merge.
