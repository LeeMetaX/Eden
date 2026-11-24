# Exceptions: @@NAME@@

The app itself is Rust using `std` only, with no third-party crates. Everything else it relies on is listed here before use, with why it is allowed and what would remove it.

| ID | What | Where | Why allowed | Removed by | Status |
|---|---|---|---|---|---|
| E1 | Rust `std` and the platform C library it links | the app binary | the app targets `std` | a `no_std` runtime | open |
| E2 | `rustc` and `cargo` | build and test host only | compilers produce the binary; not shipped | not planned | open |
| E3 | Python 3.11+ standard library | `tools/nef.py` (SDLC tool), build host only | runs the SDLC tool; not shipped | a Rust port of the tool | open |
| E4 | GitHub Actions runner, `actions/checkout`, `gh` CLI | `.github/workflows/` | CI and release publishing; not shipped | a self-hosted release host | open |
| E5 | `git` | version control, `RELEASE.json` commit id | source history | not planned | open |
