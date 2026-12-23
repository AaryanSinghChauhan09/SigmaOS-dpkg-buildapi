# AGENTS.md — SigmaOS-dpkg-buildapi

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code. No hardcoded secrets. GPL-3.0-or-later. SigmaOS identity only.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- Faithful port of the reference `dpkg-buildapi` perl script +
  `Dpkg::Control::Info`/`HashCore::parse`/`Dpkg::Deps::parse`/
  `Dpkg::BuildAPI` semantics (dpkg 1.22.x).
- Arg loop quirks replicated: unanchored `-c(.*)$`, `-?` prefix and
  `--help$` suffix matching, `--` ends options, "no arguments accepted".
- deb822 parser: tied-hash case-insensitive fields, `#` comments only at
  column 0, `.`-continuation quirk, cumulative `$.` line numbers in
  "syntax error in <desc> at line N" diagnostics, first-stanza Source /
  later-stanza Package+Architecture requirements.
- Deps: `build_dep` + `reduce_restrictions` — arch lists `[!a b]`,
  `:native`/`:any` archquals, `<profile>` DNF formulas vs
  `DEB_BUILD_PROFILES`, `>`/`<` relation deprecation warnings,
  "can't parse dependency" → whole list discarded → level 0.
- `DPKG_BUILD_API` env overrides deps entirely; levels validated
  `/^[0-9]+$/` and `<= 1`, conflict check uses dpkg version equality
  (`01` == `1`, last wins).
- Exit statuses replicate perl `die` `$!` semantics: diagnostics exit 25
  on non-tty (ENOTTY color probe), `--help`/usage errors exit 0/2.
  `DPKG_COLORS=always` emits Term::ANSIColor bold/bold-red/bold-yellow.
- Control loading via `Dpkg::Interface::Storable`: `-` stdin,
  `.gz/.bz2/.lzma/.xz` external decompressors whose exit status is
  checked at close (subprocerr), directory → "cannot close".
- Differential-verified: 265/265 scenarios identical vs real
  dpkg-buildapi 1.22.6ubuntu6.6 (stdout/stderr/rc).

## Repository Skill

- Read `.agents/skills/sigmaos-dpkg-buildapi-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
