# Changelog

## Unreleased

### Added

- faithful dpkg-buildapi parity port (265/265 differential) (2026-12-15, `b710903`)
- Add AI-AGENT-STATUS.md (2026-12-09, `ef1a994`)

### Fixed

- reset perl $! state per execute() so die status is per-run (2026-12-15, `c5cb5b6`)
- close Debian parity & test gaps and update STATUS.md (2026-12-09, `1dd5911`)

### Changed

- fix verrevcmp '~'-skip false-equality + canonical ordering (2026-12-09, `a23ae4c`)
- dpkg-buildapi: build API level reporter, 82/82 diff-verified (2026-12-09, `ef7f69d`)
