#![forbid(unsafe_code)]
//! dpkg-buildapi — report the dpkg build API level for a source package.
//!
//! Faithful port of the reference `dpkg-buildapi` perl script
//! (dpkg 1.22.x): the quirky argument loop, `Dpkg::Interface::Storable`
//! control loading, `Dpkg::Control::HashCore::parse` deb822 stanza
//! parsing (tied-hash case-insensitive fields), `Dpkg::Deps::parse`
//! with `build_dep`/`reduce_restrictions`, and `Dpkg::BuildAPI`'s
//! `get_build_api`.

use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::OnceLock;

pub const PROG: &str = "dpkg-buildapi";
const MAX_BUILD_API: &str = "1";

const USAGE: &str = "Usage: dpkg-buildapi [<option>…] [<command>]\n\nCommands:\n  -?, --help               show this help message.\n      --version            show the version.\n\nOptions:\n  -c<control-file>         get control info from this file.\n";

const VERSION: &str = "Debian dpkg-buildapi version 1.22.6.\n";

// ---------------------------------------------------------------------------
// perl $! / report model (same approach as the other dpkg ports)
// ---------------------------------------------------------------------------

static LAST_ERRNO: AtomicI32 = AtomicI32::new(0);
static USE_COLOR: OnceLock<(bool, bool)> = OnceLock::new();
static PROBE_DONE: AtomicBool = AtomicBool::new(false);

fn record_errno(e: &std::io::Error) {
    LAST_ERRNO.store(e.raw_os_error().unwrap_or(0), Ordering::Relaxed);
}

/// `setup_color()` — cached. Auto probes `-t *STDOUT or -t *STDERR`:
/// a non-tty stdout probe sets `$!` to ENOTTY before stderr is tried.
/// Returns (use_color, probe_set_entty).
fn color_probe() -> (bool, bool) {
    *USE_COLOR.get_or_init(|| {
        let mode = std::env::var("DPKG_COLORS").unwrap_or_else(|_| "auto".to_string());
        if mode == "auto" {
            if std::io::stdout().is_terminal() {
                (true, false)
            } else {
                (std::io::stderr().is_terminal(), true)
            }
        } else {
            (mode == "always", false)
        }
    })
}

fn use_color() -> bool {
    color_probe().0
}

/// First diagnostic of a run replays the probe's `$!` side effect; later
/// probes are cached like perl's `state` variable.
fn report_probe() {
    let (_, set_entty) = color_probe();
    if set_entty && !PROBE_DONE.swap(true, Ordering::Relaxed) {
        LAST_ERRNO.store(25, Ordering::Relaxed);
    }
}

/// `report_pretty` — Term::ANSIColor colored() output.
fn pretty(msg: &str, color: &str) -> String {
    if use_color() {
        format!("\x1b[{color}m{msg}\x1b[0m")
    } else {
        msg.to_string()
    }
}

/// perl `die` exit status: `$!` when nonzero, else 255.
fn die_status() -> i32 {
    let n = LAST_ERRNO.load(Ordering::Relaxed);
    if n != 0 {
        n
    } else {
        255
    }
}

/// Marker for perl `die` after the diagnostic was already printed.
pub struct Die;

/// `report(REPORT_ERROR, ...)` — progname 'bold', typename 'bold red'.
fn report_error(err: &mut dyn Write, prog: &str, msg: &str) {
    report_probe();
    let _ = writeln!(
        err,
        "{}{}: {msg}",
        pretty(&format!("{prog}: "), "1"),
        pretty("error", "1;31"),
    );
}

/// `error()`/`syserr()` — report then die.
fn fatal_error(err: &mut dyn Write, prog: &str, msg: &str) -> Die {
    report_error(err, prog, msg);
    Die
}

/// `warning()` — report, execution continues. 'bold yellow' typename.
fn warn(err: &mut dyn Write, prog: &str, msg: &str) {
    report_probe();
    let _ = writeln!(
        err,
        "{}{}: {msg}",
        pretty(&format!("{prog}: "), "1"),
        pretty("warning", "1;33"),
    );
}

fn usage_err(err: &mut dyn Write, prog: &str, msg: &str) -> i32 {
    report_error(err, prog, msg);
    let _ = writeln!(err, "\nUse --help for program usage information.");
    2
}

fn errno_text(e: &std::io::Error) -> String {
    record_errno(e);
    let s = e.to_string();
    match s.find(" (os error") {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

// ---------------------------------------------------------------------------
// perl helpers
// ---------------------------------------------------------------------------

/// perl `\s` on ASCII input.
fn is_pspace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

fn ws_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn ptrim(s: &str) -> &str {
    s.trim_matches(is_pspace)
}

fn rtrim_ps(s: &str) -> &str {
    s.trim_end_matches(is_pspace)
}

fn ltrim_ps(s: &str) -> &str {
    s.trim_start_matches(is_pspace)
}

/// perl `split ' '` — awk-style: leading/trailing ws ignored, runs of
/// whitespace are single separators.
fn perl_split_space(s: &str) -> Vec<&str> {
    s.split(is_pspace).filter(|t| !t.is_empty()).collect()
}

/// perl `split /\s*<sep>\s*/` — fields around the separator have the
/// surrounding whitespace absorbed into the match; trailing empty
/// fields are stripped, interior/leading empties kept.
fn split_dep_list(s: &str, sep: u8) -> Vec<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == sep {
            // separator match begins at the ws-run before sep — that
            // ws belongs to the match, not the previous field
            let mut ms = i;
            while ms > start && ws_byte(b[ms - 1]) {
                ms -= 1;
            }
            let mut e = i + 1;
            while e < b.len() && ws_byte(b[e]) {
                e += 1;
            }
            out.push(s[start..ms].to_string());
            i = e;
            start = e;
        } else {
            i += 1;
        }
    }
    out.push(s[start..].to_string());
    while out.last().is_some_and(|t| t.is_empty()) {
        out.pop();
    }
    out
}

// ---------------------------------------------------------------------------
// Dpkg::Interface::Storable::load — control file loading
// ---------------------------------------------------------------------------

fn compression_for(file: &str) -> Option<&'static str> {
    for (ext, prog) in [
        ("gz", "gzip"),
        ("bz2", "bzip2"),
        ("lzma", "lzma"),
        ("xz", "xz"),
    ] {
        if file.ends_with(&format!(".{ext}")) {
            return Some(prog);
        }
    }
    None
}

/// Decompressor exit status, checked by `close($fh)` → `_cleanup()` →
/// `wait_end_process` AFTER parse returns (perl `subprocerr` semantics:
/// SIGPIPE is tolerated, other failures die).
enum DecompStatus {
    Exit(i32),
    Signal(i32),
    /// spawn() itself failed
    SpawnFail,
}

struct DecompPending {
    cmdline: String,
    status: DecompStatus,
}

/// Spawn the decompressor on an already-open file; stderr is inherited
/// like perl's `exec` failure warning path. The exit status is returned
/// for the caller to check at "close" time (after parse).
fn decompress_file(f: std::fs::File, comp: &str) -> (Vec<u8>, DecompPending) {
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};
    let (prog0, args): (&str, &[&str]) = match comp {
        "gzip" => ("gunzip", &[]),
        "bzip2" => ("bunzip2", &[]),
        "lzma" => ("unxz", &["--format=lzma"]),
        "xz" => ("unxz", &["-T0"]),
        _ => unreachable!(),
    };
    let cmdline = std::iter::once(prog0)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ");
    let mut child = Command::new(prog0)
        .args(args)
        .stdin(Stdio::from(f))
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn();
    let mut out = Vec::new();
    let status = match &mut child {
        Ok(c) => {
            if let Some(mut so) = c.stdout.take() {
                use std::io::Read;
                let _ = so.read_to_end(&mut out);
            }
            match c.wait() {
                Ok(st) if st.success() => DecompStatus::Exit(0),
                Ok(st) => {
                    if let Some(sig) = st.signal() {
                        DecompStatus::Signal(sig)
                    } else {
                        DecompStatus::Exit(st.code().unwrap_or(1))
                    }
                }
                Err(_) => DecompStatus::Exit(1),
            }
        }
        Err(e) => {
            // perl: the child's exec failure surfaces via wait_child
            eprintln!("{prog0}: {e}");
            record_errno(e);
            DecompStatus::SpawnFail
        }
    };
    (out, DecompPending { cmdline, status })
}

/// `Dpkg::Interface::Storable::load` + the parse description used in
/// errors. Returns (text, desc, pending-decompressor-status).
fn load_control(path: &str) -> Result<(String, String, Option<DecompPending>), String> {
    if path == "-" {
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin().lock(), &mut buf)
            .map_err(|e| format!("cannot read -: {}", errno_text(&e)))?;
        return Ok((
            String::from_utf8_lossy(&buf).into_owned(),
            "<standard input>".into(),
            None,
        ));
    }
    let p = std::path::Path::new(path);
    if p.is_dir() {
        // open() succeeds on a dir; readline yields nothing; close()
        // fails EISDIR → syserr "cannot close".
        let e = std::io::Error::from_raw_os_error(21);
        return Err(format!("cannot close {path}: {}", errno_text(&e)));
    }
    let (bytes, pending) = if let Some(comp) = compression_for(path) {
        match std::fs::File::open(p) {
            Ok(f) => {
                let (b, pend) = decompress_file(f, comp);
                (b, Some(pend))
            }
            Err(e) => return Err(format!("cannot read {path}: {}", errno_text(&e))),
        }
    } else {
        match std::fs::read(p) {
            Ok(b) => (b, None),
            Err(e) => return Err(format!("cannot read {path}: {}", errno_text(&e))),
        }
    };
    Ok((
        String::from_utf8_lossy(&bytes).into_owned(),
        path.to_string(),
        pending,
    ))
}

/// `close($fh)` → `_cleanup()` → `subprocerr` on decompressor failure.
fn check_decomp_pending(pend: &DecompPending, prog: &str, err: &mut dyn Write) -> Result<(), Die> {
    match pend.status {
        DecompStatus::Exit(0) => Ok(()),
        DecompStatus::Signal(13) => Ok(()), // SIGPIPE tolerated
        DecompStatus::Exit(n) => Err(fatal_error(
            err,
            prog,
            &format!("{} subprocess returned exit status {}", pend.cmdline, n),
        )),
        DecompStatus::Signal(s) => Err(fatal_error(
            err,
            prog,
            &format!("{} subprocess was killed by signal {}", pend.cmdline, s),
        )),
        DecompStatus::SpawnFail => Err(fatal_error(
            err,
            prog,
            &format!("{} subprocess returned exit status 127", pend.cmdline),
        )),
    }
}

// ---------------------------------------------------------------------------
// Dpkg::Control::HashCore::parse — deb822 stanza parser
// ---------------------------------------------------------------------------

/// A parsed stanza: fields keyed by lowercased name (the tied hash
/// `lc()`s every access), value `None` models perl `undef`.
#[derive(Default)]
struct Stanza {
    fields: std::collections::BTreeMap<String, Option<String>>,
}

impl Stanza {
    fn has(&self, name: &str) -> bool {
        self.fields.contains_key(&name.to_lowercase())
    }
    /// `$self->{$name}` — undef for absent or undef-valued fields.
    fn get(&self, name: &str) -> Option<&str> {
        self.fields
            .get(&name.to_lowercase())
            .and_then(|v| v.as_deref())
    }
}

struct Parser<'a, 'b> {
    pos: usize,
    /// `$.` — 1-based count of lines consumed (cumulative across
    /// parse() calls on the same filehandle)
    lno: usize,
    lines: Vec<&'a str>,
    desc: &'a str,
    prog: &'a str,
    err: &'b mut dyn Write,
}

impl<'a, 'b> Parser<'a, 'b> {
    /// `parse_error` — "syntax error in %s at line %d: %s" then die.
    fn parse_error(&mut self, msg: &str) -> Die {
        let full = format!(
            "syntax error in {} at line {}: {}",
            self.desc, self.lno, msg
        );
        fatal_error(self.err, self.prog, &full)
    }

    /// One `Dpkg::Control->parse` call: consumes a single stanza,
    /// stopping at the first blank line or EOF. Returns None when no
    /// field was seen (`return defined($cf)`).
    fn parse_stanza(&mut self) -> Result<Option<Stanza>, Die> {
        let mut st = Stanza::default();
        let mut paraborder = true;
        let mut cf: Option<String> = None; // lc'd current field key
        while self.pos < self.lines.len() {
            let raw = self.lines[self.pos];
            self.pos += 1;
            self.lno += 1;
            let armor = raw;
            let line = rtrim_ps(raw); // chomp + s/\s+$//

            if line.is_empty() && paraborder {
                continue;
            }
            let lead = line.chars().next();
            if lead == Some('#') {
                continue;
            }
            paraborder = false;

            // field attempt: split /\s*:\s*/, line, 2. With no colon
            // the split yields the whole line as $name (undef value);
            // with a colon, name = text before it minus the \s* run,
            // value = text after it minus leading \s*.
            let (name, value) = match line.find(':') {
                Some(colon) => (rtrim_ps(&line[..colon]), ltrim_ps(&line[colon + 1..])),
                None => (line, ""),
            };
            // $name =~ /^\S+?$/ — single non-whitespace token
            if !name.is_empty() && !name.chars().any(is_pspace) {
                if lead == Some('-') {
                    return Err(self.parse_error("field cannot start with a hyphen"));
                }
                let lc = name.to_lowercase();
                if st.fields.contains_key(&lc) {
                    return Err(self.parse_error(&format!("duplicate field {name} found")));
                }
                // split drops the trailing empty field → undef value
                let v = if value.is_empty() {
                    None
                } else {
                    Some(value.to_string())
                };
                st.fields.insert(lc.clone(), v);
                cf = Some(lc);
                continue;
            }

            // continuation: m/^\s(\s*\S.*)$/ — first char ws; rstripped
            // line of len ≥ 2 always has a non-ws char in the capture.
            if lead.is_some_and(is_pspace) && line.len() > 1 {
                let Some(cfkey) = cf.clone() else {
                    return Err(self.parse_error("continued value line not in field"));
                };
                let mut cont = &line[1..];
                if !cont.is_empty() && cont.chars().all(|c| c == '.') {
                    cont = &cont[1..]; // ^\.+$ → substr(.,1)
                }
                let cur = st.fields.entry(cfkey).or_insert(None);
                let mut nv = cur.take().unwrap_or_default();
                nv.push('\n');
                nv.push_str(cont);
                *cur = Some(nv);
                continue;
            }

            if line.is_empty() {
                break; // Finished parsing one stanza.
            }
            // allow_pgp is 0 → "-----BEGIN PGP SIGNED MESSAGE-----"
            // (allowing trailing [\r\t ]*) is always an error.
            if armor
                .trim_end_matches(['\r', '\t', ' '])
                .starts_with("-----BEGIN PGP SIGNED MESSAGE-----")
            {
                return Err(self.parse_error("OpenPGP signature not allowed here"));
            }
            return Err(self.parse_error("line with unknown format (not field-colon-value)"));
        }
        Ok(cf.map(|_| st))
    }
}

/// `Dpkg::Control::Info->parse` — first stanza is the source control,
/// following stanzas are binary packages.
fn parse_info(
    text: &str,
    desc: &str,
    prog: &str,
    err: &mut dyn Write,
) -> Result<Option<Stanza>, Die> {
    let mut p = Parser {
        pos: 0,
        lno: 0,
        lines: text.lines().collect(),
        desc,
        prog,
        err,
    };
    let Some(source) = p.parse_stanza()? else {
        return Ok(None);
    };
    if !source.has("Source") {
        return Err(p.parse_error("first stanza lacks a 'Source' field"));
    }
    while let Some(pkg) = p.parse_stanza()? {
        if !pkg.has("Package") {
            return Err(p.parse_error("stanza lacks the 'Package' field"));
        }
        if !pkg.has("Architecture") {
            return Err(p.parse_error("stanza lacks the 'Architecture' field"));
        }
    }
    Ok(Some(source))
}

// ---------------------------------------------------------------------------
// Dpkg::Deps — dependency parsing with build_dep + reduce_restrictions
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Simple {
    package: String,
    relation: Option<String>, // normalized: =, <<, <=, >=, >>
    version: Option<String>,  // as written (Dpkg::Version as_string)
}

#[derive(Debug)]
enum DepNode {
    Simple(Simple),
    Or(Vec<DepNode>),
    And(Vec<DepNode>),
}

/// Result of matching the Dpkg::Deps::Simple regex.
struct ParsedDep {
    package: String,
    rel_raw: Option<String>,
    ver_raw: Option<String>,
    arches: Vec<String>,
    restr_raw: Option<String>,
}

/// Hand port of the `parse_simple` regex:
///   ^\s*([a-zA-Z0-9][a-zA-Z0-9+.-]*)(?::([a-zA-Z0-9][a-zA-Z0-9-]*))?
///   (?:\s*\(\s*(<<|<=|=|>=|>>|[<>])\s*([^\)\s]+)\s*\))?
///   (?:\s*\[\s*([^\]]+)\s*\])?((?:\s*<\s*[^>]+\s*>)+)?\s*$
fn parse_simple_regex(dep: &str, build_dep: bool) -> Option<ParsedDep> {
    let b = dep.as_bytes();
    let n = b.len();
    let skip_ws = |mut j: usize| {
        while j < n && ws_byte(b[j]) {
            j += 1;
        }
        j
    };
    let mut i = skip_ws(0);
    // package name
    if i >= n || !b[i].is_ascii_alphanumeric() {
        return None;
    }
    let start = i;
    i += 1;
    while i < n && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'+' | b'.' | b'-')) {
        i += 1;
    }
    let package = dep[start..i].to_string();

    // optional :archqual — ':' must be followed by a valid archqual or
    // the whole match fails
    if i < n && b[i] == b':' {
        let mut j = i + 1;
        if j < n && b[j].is_ascii_alphanumeric() {
            j += 1;
            while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'-') {
                j += 1;
            }
            let q = &dep[i + 1..j];
            if q == "native" && !build_dep {
                return None;
            }
            i = j;
        } else {
            return None;
        }
    }

    // optional version: \s*\(\s*(rel)\s*(ver)\s*\)
    let mut rel_raw = None;
    let mut ver_raw = None;
    let j0 = skip_ws(i);
    if j0 < n && b[j0] == b'(' {
        let mut j = skip_ws(j0 + 1);
        let rest = &dep[j..];
        // regex alternation order: <<|<=|=|>=|>>|[<>]
        let rel = ["<<", "<=", "=", ">=", ">>", "<", ">"]
            .iter()
            .find(|r| rest.starts_with(**r))
            .copied();
        let Some(rel) = rel else {
            // optional group fails → continue; '\s*$' will fail on '('
            return finish_dep(dep, i, package, None, None, build_dep);
        };
        j += rel.len();
        j = skip_ws(j);
        let vstart = j;
        while j < n && b[j] != b')' && !ws_byte(b[j]) {
            j += 1;
        }
        if j == vstart {
            return finish_dep(dep, i, package, None, None, build_dep);
        }
        let ver = &dep[vstart..j];
        j = skip_ws(j);
        if j >= n || b[j] != b')' {
            return finish_dep(dep, i, package, None, None, build_dep);
        }
        rel_raw = Some(rel.to_string());
        ver_raw = Some(ver.to_string());
        i = j + 1;
    }

    finish_dep(dep, i, package, rel_raw, ver_raw, build_dep)
}

/// Continue the regex after package[:qual][(rel ver)]: arches then
/// restrictions then \s*$. `i` is the position after the version group
/// (or after package when absent).
fn finish_dep(
    dep: &str,
    i: usize,
    package: String,
    rel_raw: Option<String>,
    ver_raw: Option<String>,
    _build_dep: bool,
) -> Option<ParsedDep> {
    let b = dep.as_bytes();
    let n = b.len();
    let skip_ws = |mut j: usize| {
        while j < n && ws_byte(b[j]) {
            j += 1;
        }
        j
    };

    // optional arches: \s*\[\s*([^\]]+)\s*\]
    let mut arches: Vec<String> = Vec::new();
    let mut i = i;
    let j = skip_ws(i);
    if j < n && b[j] == b'[' {
        if let Some(close) = dep[j + 1..].find(']') {
            let inner = &dep[j + 1..j + 1 + close];
            arches = perl_split_space(inner)
                .iter()
                .map(|s| s.to_string())
                .collect();
            i = j + 1 + close + 1;
        }
        // no ']' → optional group fails → \s*$ will fail
    }

    // optional restrictions: ((?:\s*<\s*[^>]+\s*>)+)?
    let mut restr_raw = None;
    let mut j = skip_ws(i);
    let mut collected = String::new();
    let mut any = false;
    loop {
        let k = skip_ws(j);
        if k < n && b[k] == b'<' {
            if let Some(close) = dep[k + 1..].find('>') {
                let inner = &dep[k + 1..k + 1 + close];
                // \s*[^>]+\s* requires ≥1 non-ws char inside
                if inner.trim().is_empty() {
                    break;
                }
                collected.push_str(&dep[j..k + 1 + close + 1]);
                j = k + 1 + close + 1;
                any = true;
                continue;
            }
        }
        break;
    }
    if any {
        restr_raw = Some(collected);
        i = j;
    }
    let _ = j;

    // \s*$ — only whitespace may remain
    if !dep[i..].chars().all(is_pspace) {
        return None;
    }

    Some(ParsedDep {
        package,
        rel_raw,
        ver_raw,
        arches,
        restr_raw,
    })
}

/// `debarch_is_illegal`: ^!?[a-zA-Z0-9][a-zA-Z0-9-]*$
fn arch_item_illegal(item: &str) -> bool {
    let bare = item.strip_prefix('!').unwrap_or(item);
    bare.is_empty()
        || !bare
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        || !bare.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// `parse_build_profiles` + `evaluate_restriction_formula`.
fn profile_formula_ok(raw: &str, active: &[String]) -> bool {
    // s/^\s*<\s*(.*)\s*>\s*$/$1/ — strip first '<' and last '>'
    let s = ptrim(raw);
    let Some(inner) = s.strip_prefix('<').and_then(|t| t.strip_suffix('>')) else {
        return true;
    };
    // split /\s*>\s+<\s*/ — '>' + whitespace + '<'
    let bytes = inner.as_bytes();
    let mut lists: Vec<Vec<String>> = Vec::new();
    let mut parts: Vec<&str> = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b'>' {
            let mut j = i + 1;
            let mut ws_count = 0;
            while j < bytes.len() && ws_byte(bytes[j]) {
                j += 1;
                ws_count += 1;
            }
            if ws_count > 0 && j < bytes.len() && bytes[j] == b'<' {
                let mut k = j + 1;
                while k < bytes.len() && ws_byte(bytes[k]) {
                    k += 1;
                }
                parts.push(&inner[start..i]);
                start = k;
                i = k;
                continue;
            }
        }
        i += 1;
    }
    parts.push(&inner[start..]);
    for part in parts {
        lists.push(
            perl_split_space(part)
                .iter()
                .map(|s| s.to_string())
                .collect(),
        );
    }
    // evaluate: OR over lists, AND over items
    for list in &lists {
        let mut ok = true;
        for item in list {
            // ^(!)?(.+) — '!' negates only when followed by ≥1 char
            let (negated, profile) = if item.len() > 1 && item.starts_with('!') {
                (true, item[1..].to_string())
            } else {
                (false, item.clone())
            };
            let found = active.contains(&profile);
            if found == negated {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

/// `version_normalize_relation` result for a raw regex relation.
fn normalize_relation(rel: &str) -> &'static str {
    match rel {
        "<<" => "<<",
        "<=" | "<" => "<=",
        "=" => "=",
        ">=" | ">" => ">=",
        ">>" => ">>",
        _ => unreachable!(),
    }
}

/// `Dpkg::Deps::Simple->new` + reduce_restrictions for one `|`-piece.
enum SimpleParse {
    Dep(Simple),
    /// arch/profile restriction dropped the dep
    Skipped,
    /// unparseable → caller warns "can't parse dependency"
    Bad,
}

fn parse_simple_full(
    dep_or: &str,
    build_dep: bool,
    host_arch: &str,
    active_profiles: &[String],
    prog: &str,
    err: &mut dyn Write,
) -> Result<SimpleParse, Die> {
    let Some(p) = parse_simple_regex(dep_or, build_dep) else {
        return Ok(SimpleParse::Bad);
    };
    // Simple->new → version_normalize_relation emits deprecation
    // warnings for the single-char relations BEFORE arch validation.
    if let Some(rel) = &p.rel_raw {
        match rel.as_str() {
            "<" => warn(err, prog, "relation < is deprecated: use << or <="),
            ">" => warn(err, prog, "relation > is deprecated: use >> or >="),
            _ => {}
        }
    }
    // reduce_arch: debarch_list_parse legality (error() on illegal),
    // then arch_is_concerned.
    if !p.arches.is_empty() {
        for it in &p.arches {
            if arch_item_illegal(it) {
                return Err(fatal_error(
                    err,
                    prog,
                    &format!(
                        "'{}' is not a legal architecture in list '{}'",
                        it,
                        p.arches.join(" ")
                    ),
                ));
            }
        }
        if !sigmaos_dpkg_architecture::arch_is_concerned(host_arch, &p.arches) {
            return Ok(SimpleParse::Skipped);
        }
    }
    // reduce_profiles
    if let Some(raw) = &p.restr_raw {
        if !profile_formula_ok(raw, active_profiles) {
            return Ok(SimpleParse::Skipped);
        }
    }
    Ok(SimpleParse::Dep(Simple {
        package: p.package,
        relation: p
            .rel_raw
            .as_deref()
            .map(normalize_relation)
            .map(str::to_string),
        version: p.ver_raw,
    }))
}

/// `deps_parse($line, build_dep=>1, reduce_restrictions=>1)`.
/// Ok(None) = undef (warning already emitted → DEFAULT '0').
fn deps_parse(
    dep_line: &str,
    prog: &str,
    err: &mut dyn Write,
    host_arch: &str,
    active_profiles: &[String],
) -> Result<Option<DepNode>, Die> {
    // $dep_line =~ s/\s*[\r\n]\s*/ /g — each \r\n run collapses to one
    // space, absorbing surrounding whitespace.
    let chars: Vec<char> = dep_line.chars().collect();
    let mut merged = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\r' || chars[i] == '\n' {
            while merged.ends_with(is_pspace) {
                merged.pop();
            }
            merged.push(' ');
            i += 1;
            while i < chars.len() && is_pspace(chars[i]) {
                i += 1;
            }
        } else {
            merged.push(chars[i]);
            i += 1;
        }
    }
    let dep_line = ptrim(&merged).to_string();

    // split /\s*,\s*/m
    let mut dep_list: Vec<DepNode> = Vec::new();
    for dep_and in split_dep_list(&dep_line, b',') {
        let mut or_list: Vec<DepNode> = Vec::new();
        for dep_or in split_dep_list(&dep_and, b'|') {
            match parse_simple_full(&dep_or, true, host_arch, active_profiles, prog, err)? {
                SimpleParse::Dep(s) => or_list.push(DepNode::Simple(s)),
                SimpleParse::Skipped => {}
                SimpleParse::Bad => {
                    warn(err, prog, &format!("can't parse dependency {dep_or}"));
                    return Ok(None);
                }
            }
        }
        if or_list.is_empty() {
            continue;
        }
        if or_list.len() == 1 {
            dep_list.push(or_list.pop().unwrap());
        } else {
            dep_list.push(DepNode::Or(or_list));
        }
    }
    Ok(Some(DepNode::And(dep_list)))
}

// ---------------------------------------------------------------------------
// get_build_api
// ---------------------------------------------------------------------------

fn native_arch() -> String {
    if let Ok(v) = std::env::var("DEB_HOST_ARCH") {
        if !v.is_empty() {
            return v;
        }
    }
    sigmaos_dpkg_architecture::native_arch().unwrap_or_else(|_| "amd64".into())
}

/// `version_compare` equality via our verrevcmp port (the `cmp`
/// overload on Dpkg::Version objects).
fn version_equal(a: &str, b: &str) -> bool {
    verrevcmp(a, b) == 0
}

fn verrevcmp(a: &str, b: &str) -> i32 {
    fn split_epoch(s: &str) -> (&str, &str) {
        match s.split_once(':') {
            Some((e, r)) => (e, r),
            None => ("", s),
        }
    }
    let (ea, ra) = split_epoch(a);
    let (eb, rb) = split_epoch(b);
    let na = ea.parse::<u64>().unwrap_or(0);
    let nb = eb.parse::<u64>().unwrap_or(0);
    if na != nb {
        return if na < nb { -1 } else { 1 };
    }
    let (ua, da) = ra.rsplit_once('-').unwrap_or((ra, ""));
    let (ub, db) = rb.rsplit_once('-').unwrap_or((rb, ""));
    let c = verrevcmp_upstream(ua, ub);
    if c != 0 {
        return c;
    }
    verrevcmp_upstream(da, db)
}

fn verrevcmp_upstream(a: &str, b: &str) -> i32 {
    fn order(c: u8) -> i32 {
        match c {
            0 => 0,
            b'~' => -1,
            c if c.is_ascii_alphanumeric() => c as i32,
            c => c as i32 + 256,
        }
    }
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    loop {
        let mut first_diff = 0i32;
        while a.first().is_some_and(|c| !c.is_ascii_digit())
            || b.first().is_some_and(|c| !c.is_ascii_digit())
        {
            let ac = order(*a.first().unwrap_or(&0));
            let bc = order(*b.first().unwrap_or(&0));
            if ac != bc {
                return if ac < bc { -1 } else { 1 };
            }
            if !a.is_empty() {
                a = &a[1..];
            }
            if !b.is_empty() {
                b = &b[1..];
            }
        }
        while a.first() == Some(&b'0') {
            a = &a[1..];
        }
        while b.first() == Some(&b'0') {
            b = &b[1..];
        }
        while a.first().is_some_and(u8::is_ascii_digit) && b.first().is_some_and(u8::is_ascii_digit)
        {
            if first_diff == 0 {
                first_diff = *a.first().unwrap() as i32 - *b.first().unwrap() as i32;
            }
            a = &a[1..];
            b = &b[1..];
        }
        if a.first().is_some_and(u8::is_ascii_digit) {
            return 1;
        }
        if b.first().is_some_and(u8::is_ascii_digit) {
            return -1;
        }
        if first_diff != 0 {
            return if first_diff < 0 { -1 } else { 1 };
        }
        if a.is_empty() && b.is_empty() {
            return 0;
        }
    }
}

struct Ctx<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    prog: &'a str,
}

/// DFS visit in deps_iterate order (AND/OR children in order).
fn iterate(node: &DepNode, f: &mut dyn FnMut(&Simple) -> Result<(), Die>) -> Result<(), Die> {
    match node {
        DepNode::Simple(s) => f(s),
        DepNode::Or(v) | DepNode::And(v) => {
            for d in v {
                iterate(d, f)?;
            }
            Ok(())
        }
    }
}

fn finish_level(level: &str, ctx: &mut Ctx) -> Result<i32, Die> {
    if level.is_empty() || !level.bytes().all(|b| b.is_ascii_digit()) {
        return Err(fatal_error(
            ctx.err,
            ctx.prog,
            &format!("invalid dpkg build API level '{level}'"),
        ));
    }
    let stripped = level.trim_start_matches('0');
    let stripped = if stripped.is_empty() { "0" } else { stripped };
    if stripped.len() > MAX_BUILD_API.len()
        || (stripped.len() == MAX_BUILD_API.len() && stripped > MAX_BUILD_API)
    {
        return Err(fatal_error(
            ctx.err,
            ctx.prog,
            &format!("dpkg build API level '{level}' greater than max '1'"),
        ));
    }
    let _ = writeln!(ctx.out, "{level}");
    Ok(0)
}

fn run(args: &[String], prog: &str, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, Die> {
    let mut ctx = Ctx { out, err, prog };
    let mut controlfile = "debian/control".to_string();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        // m/^-\?|--help$/ — '-?' prefix or anything ending '--help'
        if a.starts_with("-?") || a.ends_with("--help") {
            let _ = write!(ctx.out, "{USAGE}");
            return Ok(0);
        } else if a == "--version" {
            let _ = write!(ctx.out, "{VERSION}");
            return Ok(0);
        } else if let Some(pos) = a.find("-c") {
            // m/-c(.*)$/ — unanchored; first '-c' substring wins
            controlfile = a[pos + 2..].to_string();
        } else if a == "--" {
            break;
        } else if a.starts_with('-') {
            return Ok(usage_err(ctx.err, prog, &format!("unknown option '{a}'")));
        } else {
            return Ok(usage_err(ctx.err, prog, "no arguments accepted"));
        }
        i += 1;
    }

    // Dpkg::Control::Info->new($controlfile) — eager load+parse.
    // '' is falsy → no load at all.
    let mut source: Option<Stanza> = None;
    if !controlfile.is_empty() {
        match load_control(&controlfile) {
            Ok((text, desc, pend)) => {
                source = parse_info(&text, &desc, prog, ctx.err)?;
                // close($fh) happens inside load() right after parse —
                // before get_build_api runs.
                if let Some(p) = &pend {
                    check_decomp_pending(p, prog, ctx.err)?;
                }
            }
            Err(msg) => return Err(fatal_error(ctx.err, prog, &msg)),
        }
    }

    // get_build_api($ctrl)
    let level = match &source {
        None => get_build_api_level(&|_| None, false, prog, ctx.err)?,
        Some(src) => get_build_api_level(
            &|name| src.get(name).map(|s| s.to_string()),
            true,
            prog,
            ctx.err,
        )?,
    };

    finish_level(&level, &mut ctx)
}

/// `get_build_api($ctrl)` — resolves and validates the dpkg build API
/// level without printing it. `field(name)` resolves a source-stanza
/// field (case-insensitive) to its raw value; `has_ctrl` models whether
/// a control object was passed at all (perl `defined $ctrl`). Fatal
/// perl `die`s print the diagnostic and return [`Die`].
pub fn get_build_api_level(
    field: &dyn Fn(&str) -> Option<String>,
    has_ctrl: bool,
    prog: &str,
    err: &mut dyn Write,
) -> Result<String, Die> {
    // Dpkg::BuildEnv::has = exists $ENV{...}
    if std::env::var_os("DPKG_BUILD_API").is_some() {
        return validate_level(
            std::env::var("DPKG_BUILD_API").unwrap_or_default(),
            prog,
            err,
        );
    }
    if !has_ctrl {
        return validate_level("0".into(), prog, err);
    }
    // deps_concat(map {$src->{$_}} qw(BD BDI BDA))
    let mut lists: Vec<String> = Vec::new();
    for f in ["Build-Depends", "Build-Depends-Indep", "Build-Depends-Arch"] {
        if let Some(v) = field(f) {
            lists.push(v);
        }
    }
    let dep_text = lists.join(", ");
    if dep_text.is_empty() {
        return validate_level("0".into(), prog, err);
    }
    let host_arch = native_arch();
    // DEB_BUILD_PROFILES: has → split ' ', else empty
    let active_profiles: Vec<String> = match std::env::var_os("DEB_BUILD_PROFILES") {
        Some(v) => v
            .to_string_lossy()
            .split(is_pspace)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect(),
        None => Vec::new(),
    };
    match deps_parse(&dep_text, prog, err, &host_arch, &active_profiles)? {
        None => validate_level("0".into(), prog, err), // undef → DEFAULT, early return
        Some(root) => {
            let mut api_deps: Vec<(Option<String>, Option<String>)> = Vec::new();
            iterate(&root, &mut |dep| {
                if dep.package == "dpkg-build-api" {
                    api_deps.push((dep.relation.clone(), dep.version.clone()));
                }
                Ok(())
            })?;
            let mut level: Option<String> = None;
            for (relation, version) in api_deps {
                match relation.as_deref() {
                    Some("=") => {}
                    _ => {
                        return Err(fatal_error(
                            err,
                            prog,
                            "dpkg build API level needs an exact version",
                        ));
                    }
                }
                if let (Some(old), Some(v)) = (&level, &version) {
                    if !version_equal(old, v) {
                        return Err(fatal_error(
                            err,
                            prog,
                            &format!(
                                "dpkg build API level with conflicting versions: {old} vs {v}"
                            ),
                        ));
                    }
                }
                level = version.or(level);
            }
            validate_level(level.unwrap_or_else(|| "0".into()), prog, err)
        }
    }
}

/// Level validation shared by `get_build_api` and the CLI output path.
fn validate_level(level: String, prog: &str, err: &mut dyn Write) -> Result<String, Die> {
    if level.is_empty() || !level.bytes().all(|b| b.is_ascii_digit()) {
        return Err(fatal_error(
            err,
            prog,
            &format!("invalid dpkg build API level '{level}'"),
        ));
    }
    let stripped = level.trim_start_matches('0');
    let stripped = if stripped.is_empty() { "0" } else { stripped };
    if stripped.len() > MAX_BUILD_API.len()
        || (stripped.len() == MAX_BUILD_API.len() && stripped > MAX_BUILD_API)
    {
        return Err(fatal_error(
            err,
            prog,
            &format!("dpkg build API level '{level}' greater than max '{MAX_BUILD_API}'"),
        ));
    }
    Ok(level)
}

/// Run dpkg-buildapi. `args` excludes argv[0]. Fatal perl `die`s
/// return perl's `$!`-derived exit status (the diagnostic was already
/// printed by `fatal_error`).
pub fn execute(args: &[String], prog: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // Fresh-process semantics: $! starts clear and setup_color's ENOTTY
    // side effect replays on this run's first diagnostic.
    LAST_ERRNO.store(0, Ordering::Relaxed);
    PROBE_DONE.store(false, Ordering::Relaxed);
    match run(args, prog, out, err) {
        Ok(rc) => rc,
        Err(_) => die_status(),
    }
}

#[cfg(test)]
mod version_tests {
    use super::version_equal;

    #[test]
    fn arrange_versions_act_eq_assert_dpkg_semantics() {
        for (a, b) in [
            ("1.0", "1.0"),
            ("1.0-1", "1.0-1"),
            ("1:2.0-1", "1:2.0-1"),
            ("1.02", "1.2"),
            ("1.0-0", "1.0"),
            ("1.0-01", "1.0-1"),
        ] {
            assert!(version_equal(a, b), "{a} should equal {b}");
        }
        for (a, b) in [
            ("1.0", "1.1"),
            ("1:1.0", "2.0"),
            ("1.0~a", "1.0a"),
            ("1.0~~", "1.0~"),
            ("1.0-0~x", "1.0"),
            ("1.0-0a", "1.0"),
            ("2.10", "2.9"),
        ] {
            assert!(!version_equal(a, b), "{a} should NOT equal {b}");
        }
    }
}
