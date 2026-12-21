# SigmaOS-dpkg-buildapi

dpkg-buildapi-compatible dpkg build API level reporter

## Overview

`SigmaOS-dpkg-buildapi` — dpkg-buildapi-compatible dpkg build API level reporter. It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## Verification

Differential-verified: 265/265 scenarios identical vs real dpkg-buildapi 1.22.6ubuntu6.6 (stdout/stderr/rc).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
