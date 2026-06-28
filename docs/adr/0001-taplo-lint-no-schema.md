# `taplo-lint` runs with `--no-schema` until taplo 0.10 ships in pre-commit

tapzoned is a Cargo project, so JSON-schema validation of `Cargo.toml`
would be worth having — a mistyped key or wrong-typed value caught at
commit time. The obvious move is to let `taplo-lint` validate against the
schemastore catalog. We don't: the pinned `ComPWA/taplo-pre-commit` v0.9.3
(taplo CLI 0.9.3) **crashes on every run** with `failed to load schema
catalog: data did not match any variant of untagged enum SchemaCatalog` —
that release can't decode the current schemastore.org catalog format. So
`taplo-lint` runs with `--no-schema`, matching the chezmoi dotfiles repo:
syntax and semantic linting, no schema.

This is a deliberate hold, not a permanent no. taplo CLI **0.10.0 fixes
the catalog crash** — verified by building it from crates.io and linting
this repo. Two findings from that test pin down the eventual upgrade:
0.10's _automatic_ catalog association still silently skips `Cargo.toml`
validation (a non-string `version` slipped through), so schemas must be
wired by a **direct rule**; and 0.10 is **not yet reachable through any
pre-commit-managed channel** — the wrapper hard-pins `taplo==0.9.3`, PyPI
tops out at 0.9.3, and npm at 0.7.0. Adopting 0.10 today would mean a
`local`/`system` hook against a hand-installed `cargo install taplo-cli`,
trading the managed model for a dev-time dependency.

Revisit when `ComPWA/taplo-pre-commit` publishes a v0.10 tag: bump `rev`,
drop `--no-schema`, and turn schema validation on with a direct
association in `.taplo.toml` (the catalog path does not validate even in
0.10):

```toml
[[rule]]
include = ["Cargo.toml"]
[rule.schema]
path = "https://json.schemastore.org/cargo.json"
```
