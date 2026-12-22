# SigmaOS-dpkg-buildapi Component Wiki

dpkg-buildapi-compatible dpkg build API level reporter

## Overview

SigmaOS-dpkg-buildapi is a SigmaOS component. **Language:** rust · **Tier:** 2 · **Stability:** beta

**Provides:** `dpkg-buildapi`, `sigmaos-dpkg-buildapi`

**Depends on:** `SigmaOS-dpkg-architecture`

**License:** GPL-3.0-or-later · **Maturity:** Implemented

**Test evidence:** cargo test (8 tests); 265/265 differential scenarios vs real dpkg-buildapi 1.22.6ubuntu6.6 (stdout/stderr/rc byte-identical)

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** dpkg-dev script family parity sweep

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
