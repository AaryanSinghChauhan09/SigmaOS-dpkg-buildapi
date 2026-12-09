# SigmaOS-dpkg-buildapi

`dpkg-buildapi`-compatible reporter for the dpkg build API level:
reads `debian/control` (or `-c<file>`), extracts
`dpkg-build-api (= N)` from `Build-Depends{,-Indep,-Arch}`, honours
`DPKG_BUILD_API`, and prints the level (default `0`, max `1`).

## Fidelity

Differential-verified against the reference `dpkg-buildapi` 1.22.6:
**82/82 scenarios byte-identical** — dep grammar (`(= N)`, arch
`[...]`/profile `<...>` restrictions evaluated against `DEB_HOST_ARCH`),
`|`-alternatives, `:`-qualifiers, unparseable-dep warning discarding the
whole list, duplicate-field control errors, perl `die` exit codes
(25/2), and the lazy-control-read env short-circuit.
