# SigmaOS-dpkg-buildapi — Status, Connections & AI Agent Development Rules

> **Last Inspected:** 2026-12-08 | **Component ID:** `sigmaos-dpkg-buildapi` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** dpkg-buildapi-compatible dpkg build API level reporter
- **Working State:** **Implemented & Tested**
- **Component Metadata:** Name `SigmaOS-dpkg-buildapi` · Version `0.1.0` · Kind `component` · Category `unclassified`
- **Declared Maturity:** `Implemented` | **Active Registry (`COMPONENTS-ACTIVE.toml`):** No
- **Test Evidence:** cargo test; 82/82 differential scenarios vs real dpkg-buildapi 1.22.6
- **Next Milestone:** Dpkg::Deps full grammar parity
- **Primary Language & Build:** `Rust` (`Cargo.toml`)
- **Codebase Footprint:** 4 source file(s), 771 non-empty LOC, 1 dedicated test file(s), Unit/Inline Tests: Yes
- **Rust Safety Guard:** Missing `#![forbid(unsafe_code)]`
- **Cargo Crates:** `sigmaos-dpkg-architecture`
- **CI Workflows:** None found in `.github/workflows/`
- **Git State:** Branch `main` · Remote `https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg-buildapi.git` · Last Commit: `b58af0e (2026-12-09) docs: refresh AI-AGENT-STATUS.md (generated status, connections, agent rules)` · Dirty Paths: 0

## 2. Connection Status (SigmaOS Fleet Interconnectivity)

- **Provides:** dpkg-buildapi, sigmaos-dpkg-buildapi
- **Consolidation / Suite Status:** Standalone (not part of a consolidated suite in `CONSOLIDATION.toml`)
- **Fleet Control Plane (`SigmaOS`):** `tools-sigmaos.sh` Present · `AGENTS.md` Present · `COMPONENTS.toml` Not Registered
- **GitHub Wiki Staging (`wiki/`):** Missing
- **Reverse Dependents (0):** None
- **Declared Dependencies (1, 0 unresolved):**
- `SigmaOS-dpkg-architecture` -> Resolved to sibling `SigmaOS-dpkg-architecture` (Maturity: `Implemented`, LOC: 4895)

## 3. AI Agent Rules for Future Development

### 3.1 Core SigmaOS Engineering Rules (Mandatory)

- **No Demo & No Stub:** Every scaffold or placeholder must be upgraded to real, tested, production-ready code. Never leave `todo!()`, `unimplemented!()`, or dummy outputs.
- **SigmaOS Identity Only:** Shipped code, comments, UI strings, and docs must carry SigmaOS identity only — never reference upstream/external project names in shipped code or UI.
- **Verification Gate:** Before marking any change done:
  - Enforce `#![forbid(unsafe_code)]` in crate root (`src/lib.rs` / `src/main.rs`).
  - Run `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build`, and `cargo test`.
- **Testing Standard (AAA + FIRST):** Write Fast, Isolated, Repeatable, Self-Validating, Timely tests using Arrange-Act-Assert, including deterministic failure-path tests.
- **Security & Git Hygiene:** Single `main` branch (feature branches only for tested work, merged after tests pass). Never commit secrets/keys/tokens; use env vars or SigmaOS secret manager. Maintain `GPL-3.0-or-later` licensing and SOLID/DRY/KISS/YAGNI principles.
- **Registry Sync:** Keep `COMPONENT.toml` truthful and run `make verify` in `SigmaOS` when changing `[contract]` `provides` or `depends_on`.

### 3.2 Domain-Specific Rules (Web Suite, Browser, HTTP/RPC & App Environments)

Architectural and reliability patterns inspired by mature open-source components in this domain:

- **Comparable Open-Source Inspirations:** Servo & Chromium (origin isolation & multi-process sandboxing); axum & tonic (typed HTTP/gRPC middleware & backpressure); Wasmtime (capability-based WASI sandboxing).

- Enforce offline-first, zero-CDN asset delivery, strict CSP headers, and origin/capability isolation.
- Apply bounded concurrency, request timeouts, and graceful backpressure on all server/client endpoints.
- Validate and sanitize all external inputs at the boundary using strong typed schemas.
- Test middleware auth, rate-limiting, malformed payloads, and cancellation paths.

## 4. Future Development Plan (Open-Source Inspired Roadmap)

### 4.1 Immediate Actions (Stabilize & Verify)

- [ ] Add `#![forbid(unsafe_code)]` to the crate root and verify `cargo clippy -- -D warnings` passes.
- [ ] Add `.github/workflows/` CI validation workflow.
- [ ] Generate clean component documentation in `wiki/` and sync to the SigmaOS GitHub Wiki.
- [ ] Deliver declared next milestone: Dpkg::Deps full grammar parity.

### 4.2 Architecture & Feature Roadmap (Web Suite, Browser, HTTP/RPC & App Environments)

1. Enforce zero-CDN offline-first bundling, strict CSP, and WASI/origin capability sandboxing (Servo/Wasmtime pattern).
2. Add typed request/response schema validation, backpressure limits, and graceful cancellation tests.
3. Verify end-to-end API contracts against dependent SigmaOS web/app components.

### Debian-Track Readiness (Debian/Mint-style stability)

1. **dpkg parity** — this is a `dpkg-dev`/`debhelper`-family tool; keep
   semantics aligned with Debian trixie's `dpkg` so packages built for
   `trixie-sigmaos` remain installable by stock `dpkg`.
2. **Verification** — validate generated control fields and build
   artifacts with `dpkg-deb --info`/`lintian` in CI.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Next milestone:** dpkg-dev script family parity sweep
- **Test evidence:** cargo test (8 tests); 265/265 differential scenarios vs real dpkg-buildapi 1.22.6ubuntu6.6 (stdout/stderr/rc byte-identical)
- Declared next milestone: dpkg-dev script family parity sweep
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
