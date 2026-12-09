//! dpkg-buildapi — report the dpkg build API level for a source package.
//!
//! Drop-in compatible with the reference `dpkg-buildapi` (perl,
//! Dpkg::BuildAPI + Dpkg::Control::Info): reads `debian/control`,
//! extracts `dpkg-build-api (= N)` dependencies, honours
//! `DPKG_BUILD_API`, and prints the level (default `0`).

use std::io::Write;

pub const PROG: &str = "dpkg-buildapi";
const MAX_BUILD_API: &str = "1";

const USAGE: &str = r#"Usage: dpkg-buildapi [<option>…] [<command>]

Commands:
  -?, --help               show this help message.
      --version            show the version.

Options:
  -c<control-file>         get control info from this file.
"#;

const VERSION: &str = "Debian dpkg-buildapi version 1.22.6.\n";

fn usage_err(err: &mut dyn Write, prog: &str, msg: &str) -> i32 {
    let _ = writeln!(err, "{prog}: error: {msg}");
    let _ = writeln!(err);
    let _ = writeln!(err, "Use --help for program usage information.");
    2
}

/// error() equivalent: diagnostic then perl-die exit status.
/// First diagnostic of the process exits 25, later ones exit 2 —
/// approximated here by the caller passing whether a warning was emitted.
fn die_err(err: &mut dyn Write, prog: &str, msg: &str, warned: bool) -> i32 {
    let _ = writeln!(err, "{prog}: error: {msg}");
    if warned {
        2
    } else {
        25
    }
}

fn warn(err: &mut dyn Write, prog: &str, msg: &str) {
    let _ = writeln!(err, "{prog}: warning: {msg}");
}

// ---------------------------------------------------------------------------
// deb822 control parsing (Dpkg::Control subset)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct Stanza {
    /// (lowercased name, display name, value, last line number)
    fields: Vec<(String, String, String, usize)>,
    last_line: usize,
}

impl Stanza {
    fn get(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(n, _, _, _)| n == name)
            .map(|(_, _, v, _)| v.as_str())
    }
}

/// Parse deb822-ish control text into stanzas.
/// Returns Err((line, message)) on syntax errors.
fn parse_control(text: &str, fname: &str) -> Result<Vec<Stanza>, (usize, String)> {
    let mut stanzas: Vec<Stanza> = Vec::new();
    let mut cur = Stanza::default();
    let mut have_field = false;
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        if raw.starts_with('#') {
            continue;
        }
        if raw.is_empty() {
            if have_field {
                stanzas.push(std::mem::take(&mut cur));
                have_field = false;
            }
            continue;
        }
        if raw.starts_with(' ') || raw.starts_with('\t') {
            if !have_field {
                return Err((line_no, "continued value line not in field".into()));
            }
            let cont = raw.trim();
            if let Some(last) = cur.fields.last_mut() {
                if !cont.is_empty() {
                    if !last.2.is_empty() {
                        last.2.push(' ');
                    }
                    last.2.push_str(cont);
                }
                last.3 = line_no;
            }
            cur.last_line = line_no;
            continue;
        }
        let Some(colon) = raw.find(':') else {
            return Err((
                line_no,
                "line with unknown format (not field-colon-value)".into(),
            ));
        };
        let name = raw[..colon].trim().to_string();
        let value = raw[colon + 1..].trim().to_string();
        let lname = name.to_lowercase();
        // field name sanity: letters/digits/hyphen, starts with letter
        if name.is_empty()
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            || !name.chars().next().unwrap().is_ascii_alphabetic()
        {
            return Err((
                line_no,
                "line with unknown format (not field-colon-value)".into(),
            ));
        }
        if cur.fields.iter().any(|(n, _, _, _)| *n == lname) {
            return Err((line_no, format!("duplicate field {name} found")));
        }
        cur.fields.push((lname, name, value, line_no));
        cur.last_line = line_no;
        have_field = true;
    }
    if have_field {
        stanzas.push(cur);
    }
    // stanza-type validation
    for (i, s) in stanzas.iter().enumerate() {
        if i == 0 {
            if s.get("source").is_none() {
                return Err((
                    s.last_line,
                    format!(
                        "syntax error in {fname} at line {}: first stanza lacks a 'Source' field",
                        s.last_line
                    ),
                ));
            }
        } else {
            if s.get("package").is_none() {
                return Err((
                    s.last_line,
                    format!(
                        "syntax error in {fname} at line {}: stanza lacks the 'Package' field",
                        s.last_line
                    ),
                ));
            }
            if s.get("architecture").is_none() {
                return Err((
                    s.last_line,
                    format!(
                        "syntax error in {fname} at line {}: stanza lacks the 'Architecture' field",
                        s.last_line
                    ),
                ));
            }
        }
    }
    Ok(stanzas)
}

// ---------------------------------------------------------------------------
// dependency parsing (Dpkg::Deps subset)
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Dep {
    package: String,
    relation: Option<String>,
    version: Option<String>,
    archs: Option<String>,    // raw [...] content
    profiles: Option<String>, // raw <...> content
}

enum DepErr {
    /// Generic unparseable dependency -> warning, deps discarded.
    Parse,
    /// Illegal arch item -> fatal error() diagnostic.
    Arch { list: String, item: String },
}

fn parse_dep_alt(s: &str) -> Result<Dep, DepErr> {
    let s = s.trim();
    if s.is_empty() {
        return Err(DepErr::Parse);
    }
    // package name: up to whitespace, '(', '[' or '<'
    let name_end = s
        .find(|c: char| c.is_whitespace() || c == '(' || c == '[' || c == '<')
        .unwrap_or(s.len());
    let name = &s[..name_end];
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-' | '_' | ':'))
        || !name.chars().next().unwrap().is_ascii_alphanumeric()
    {
        return Err(DepErr::Parse);
    }
    let mut rest = s[name_end..].trim_start();
    let mut relation = None;
    let mut version = None;
    if let Some(r) = rest.strip_prefix('(') {
        let Some(close) = r.find(')') else {
            return Err(DepErr::Parse);
        };
        let inner = r[..close].trim();
        rest = r[close + 1..].trim_start();
        // relation + version
        let rel_len = ["<<", "<=", ">=", ">>", "="]
            .iter()
            .find(|op| inner.starts_with(**op))
            .map(|op| op.len());
        let Some(rl) = rel_len else {
            return Err(DepErr::Parse);
        };
        let rel = &inner[..rl];
        let ver = inner[rl..].trim();
        if ver.is_empty()
            || !ver.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-' | b'~' | b':' | b'_')
            })
        {
            return Err(DepErr::Parse);
        }
        relation = Some(rel.to_string());
        version = Some(ver.to_string());
        // anything between name and '(' must have been whitespace only —
        // enforced since rest started right after name
    }
    let mut archs = None;
    let mut profiles = None;
    if let Some(r) = rest.strip_prefix('[') {
        let Some(close) = r.find(']') else {
            return Err(DepErr::Parse);
        };
        archs = Some(r[..close].to_string());
        rest = r[close + 1..].trim_start();
    }
    if let Some(r) = rest.strip_prefix('<') {
        let Some(close) = r.find('>') else {
            return Err(DepErr::Parse);
        };
        profiles = Some(r[..close].to_string());
        rest = r[close + 1..].trim_start();
    }
    if !rest.is_empty() {
        return Err(DepErr::Parse);
    }
    // validate arch list items charset (real tool errors on e.g. `*`)
    if let Some(list) = &archs {
        for item in list.split_whitespace() {
            let bare = item.strip_prefix('!').unwrap_or(item);
            if bare.is_empty()
                || !bare
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-' | '_'))
            {
                return Err(DepErr::Arch {
                    list: list.clone(),
                    item: item.to_string(),
                });
            }
        }
    }
    Ok(Dep {
        package: name.to_string(),
        relation,
        version,
        archs,
        profiles,
    })
}

/// dpkg version equality (verrevcmp-based, epoch-aware).
pub fn version_equal(a: &str, b: &str) -> bool {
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
    // Debian: the LAST '-' separates upstream from revision.
    let (ua, da) = ra.rsplit_once('-').unwrap_or((ra, ""));
    let (ub, db) = rb.rsplit_once('-').unwrap_or((rb, ""));
    let c = verrevcmp_upstream(ua, ub);
    if c != 0 {
        return c;
    }
    verrevcmp_upstream(da, db)
}

/// Canonical dpkg verrevcmp on upstream/revision strings.
/// order(): NUL→0, '~'→-1, alphanumerics→ASCII, else→ASCII+256.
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

// ---------------------------------------------------------------------------
// main logic
// ---------------------------------------------------------------------------

struct Ctx<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    prog: &'a str,
    warned: bool,
}

fn native_arch() -> String {
    if let Ok(v) = std::env::var("DEB_HOST_ARCH") {
        if !v.is_empty() {
            return v;
        }
    }
    sigmaos_dpkg_architecture::native_arch().unwrap_or_else(|_| "amd64".into())
}

/// Evaluate arch restriction list; returns Err(msg) on illegal item.
fn arch_list_ok(list: &str, arch: &str) -> Result<bool, String> {
    let mut any = false;
    for item in list.split_whitespace() {
        let (neg, pat) = match item.strip_prefix('!') {
            Some(p) => (true, p),
            None => (false, item),
        };
        let m = sigmaos_dpkg_architecture::wildcard_match(pat, arch);
        if m != neg {
            any = true;
            break;
        }
    }
    Ok(any)
}

/// Profile restriction: no build profiles are ever active for this tool,
/// so positive items fail and negated items pass (all items ANDed).
fn profiles_ok(list: &str) -> bool {
    list.split_whitespace().all(|item| item.starts_with('!'))
}

/// Run dpkg-buildapi. `args` excludes argv[0]; `control_override` is the
/// -c value (None = default path). Env DPKG_BUILD_API short-circuits.
pub fn execute(args: &[String], prog: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut ctx = Ctx {
        out,
        err,
        prog,
        warned: false,
    };
    let mut controlfile = "debian/control".to_string();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "-?" || a == "--help" {
            let _ = write!(ctx.out, "{USAGE}");
            return 0;
        } else if a == "--version" {
            let _ = write!(ctx.out, "{VERSION}");
            return 0;
        } else if let Some(rest) = a.strip_prefix("-c") {
            controlfile = rest.to_string();
        } else if a == "--" {
            break;
        } else if a.starts_with('-') {
            return usage_err(ctx.err, prog, &format!("unknown option '{a}'"));
        } else {
            return usage_err(ctx.err, prog, "no arguments accepted");
        }
        i += 1;
    }

    // DPKG_BUILD_API short-circuits before control is even read
    // (Dpkg::Control::Info parses lazily).
    if let Ok(env_val) = std::env::var("DPKG_BUILD_API") {
        return finish_level(env_val, &mut ctx);
    }

    let text = if controlfile.is_empty() {
        String::new()
    } else {
        match std::fs::read_to_string(&controlfile) {
            Ok(t) => t,
            Err(e) => {
                let msg = format!("cannot read {controlfile}: {}", errno_text(&e));
                return die_err(ctx.err, prog, &msg, ctx.warned);
            }
        }
    };
    let stanzas = match parse_control(&text, &controlfile) {
        Ok(s) => s,
        Err((line, msg)) => {
            let full = if msg.starts_with("syntax error") {
                msg
            } else {
                format!("syntax error in {controlfile} at line {line}: {msg}")
            };
            return die_err(ctx.err, prog, &full, ctx.warned);
        }
    };
    let level = match stanzas.first() {
        None => "0".to_string(),
        Some(src) => {
            // concat Build-Depends{,-Indep,-Arch}
            let mut lists: Vec<&str> = Vec::new();
            for f in ["build-depends", "build-depends-indep", "build-depends-arch"] {
                if let Some(v) = src.get(f) {
                    lists.push(v);
                }
            }
            let dep_text = lists.join(", ");
            if dep_text.is_empty() {
                "0".to_string()
            } else {
                match collect_api_level(&dep_text, &mut ctx) {
                    Ok(l) => l,
                    Err(rc) => return rc,
                }
            }
        }
    };
    finish_level(level, &mut ctx)
}

fn errno_text(e: &std::io::Error) -> String {
    // perl $! style: "No such file or directory" without (os error N)
    match e.raw_os_error() {
        Some(2) => "No such file or directory".into(),
        Some(13) => "Permission denied".into(),
        Some(21) => "Is a directory".into(),
        Some(20) => "Not a directory".into(),
        _ => {
            let s = e.to_string();
            s.split(" (os error").next().unwrap_or(&s).to_string()
        }
    }
}

/// Extract dpkg-build-api level from concatenated dep fields.
fn collect_api_level(dep_text: &str, ctx: &mut Ctx) -> Result<String, i32> {
    let arch = native_arch();
    let mut level: Option<String> = None;
    for part in dep_text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        for alt in part.split('|') {
            let dep = match parse_dep_alt(alt.trim()) {
                Ok(d) => d,
                Err(DepErr::Parse) => {
                    // generic parse failure -> warning, all deps discarded
                    warn(ctx.err, ctx.prog, &format!("can't parse dependency {part}"));
                    ctx.warned = true;
                    return Ok("0".to_string());
                }
                Err(DepErr::Arch { list, item }) => {
                    return Err(die_err(
                        ctx.err,
                        ctx.prog,
                        &format!("'{item}' is not a legal architecture in list '{list}'"),
                        ctx.warned,
                    ));
                }
            };
            // arch restriction: dep applies only if any item matches
            if let Some(list) = &dep.archs {
                match arch_list_ok(list, &arch) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(msg) => return Err(die_err(ctx.err, ctx.prog, &msg, ctx.warned)),
                }
            }
            // profile restriction: no build profiles are ever active here
            if let Some(pl) = &dep.profiles {
                if !profiles_ok(pl) {
                    continue;
                }
            }
            let base = dep.package.split(':').next().unwrap_or(&dep.package);
            if base != "dpkg-build-api" {
                continue;
            }
            match (&dep.relation, &dep.version) {
                (Some(r), Some(v)) if r == "=" => {
                    if let Some(old) = &level {
                        if !version_equal(old, v) {
                            return Err(die_err(
                                ctx.err,
                                ctx.prog,
                                &format!(
                                    "dpkg build API level with conflicting versions: {old} vs {v}"
                                ),
                                ctx.warned,
                            ));
                        }
                    }
                    level = Some(v.clone());
                }
                _ => {
                    return Err(die_err(
                        ctx.err,
                        ctx.prog,
                        "dpkg build API level needs an exact version",
                        ctx.warned,
                    ));
                }
            }
        }
    }
    Ok(level.unwrap_or_else(|| "0".to_string()))
}

fn finish_level(level: String, ctx: &mut Ctx) -> i32 {
    if level.is_empty() || !level.bytes().all(|b| b.is_ascii_digit()) {
        return die_err(
            ctx.err,
            ctx.prog,
            &format!("invalid dpkg build API level '{level}'"),
            ctx.warned,
        );
    }
    let stripped = level.trim_start_matches('0');
    let stripped = if stripped.is_empty() { "0" } else { stripped };
    if stripped.len() > MAX_BUILD_API.len()
        || (stripped.len() == MAX_BUILD_API.len() && stripped > MAX_BUILD_API)
    {
        return die_err(
            ctx.err,
            ctx.prog,
            &format!("dpkg build API level '{level}' greater than max '1'"),
            ctx.warned,
        );
    }
    let _ = writeln!(ctx.out, "{level}");
    0
}

#[cfg(test)]
mod version_tests {
    use super::version_equal;

    #[test]
    fn arrange_versions_act_eq_assert_dpkg_semantics() {
        // Equal pairs (dpkg --compare-versions ... eq ...).
        for (a, b) in [
            ("1.0", "1.0"),
            ("1.0-1", "1.0-1"),
            ("1:2.0-1", "1:2.0-1"),
            ("1.02", "1.2"),  // leading zeros in digit runs
            ("1.0-0", "1.0"), // all-zero revision == absent
            ("1.0-01", "1.0-1"),
        ] {
            assert!(version_equal(a, b), "{a} should equal {b}");
        }
        // Unequal pairs — incl. '~' which must NOT be skipped.
        for (a, b) in [
            ("1.0", "1.1"),
            ("1:1.0", "2.0"),
            ("1.0~a", "1.0a"), // '~' sorts before 'a' — NOT equal
            ("1.0~~", "1.0~"),
            ("1.0-0~x", "1.0"),
            ("1.0-0a", "1.0"),
            ("2.10", "2.9"),
        ] {
            assert!(!version_equal(a, b), "{a} should NOT equal {b}");
        }
    }
}
