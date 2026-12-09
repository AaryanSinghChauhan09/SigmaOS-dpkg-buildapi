//! Integration tests for dpkg-buildapi.

use sigmaos_dpkg_buildapi as ba;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn fixture(control: &str) -> (std::path::PathBuf, String) {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("bapi-test-{}-{n}", std::process::id()));
    let path = dir.join("control");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, control).unwrap();
    let carg = format!("-c{}", path.display());
    (dir, carg)
}

fn run(control: &str, extra: &[&str]) -> (String, String, i32) {
    let (dir, carg) = fixture(control);
    let mut argv: Vec<String> = vec![carg];
    argv.extend(extra.iter().map(|s| s.to_string()));
    let mut out = Vec::new();
    let mut err = Vec::new();
    let rc = ba::execute(&argv, "dpkg-buildapi", &mut out, &mut err);
    std::fs::remove_dir_all(&dir).unwrap();
    (
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
        rc,
    )
}

#[test]
fn levels_and_dep_semantics() {
    let cases: &[(&str, &str, i32)] = &[
        ("Source: f\n", "0\n", 0),
        ("Source: f\nBuild-Depends: dpkg-build-api(= 1)\n", "1\n", 0),
        ("Source: f\nBuild-Depends: dpkg-build-api(= 0)\n", "0\n", 0),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 01)\n",
            "01\n",
            0,
        ),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 1) [hurd-any]\n",
            "0\n",
            0,
        ),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 1) [amd64 i386]\n",
            "1\n",
            0,
        ),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 1) <!cross>\n",
            "1\n",
            0,
        ),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 1) <cross>\n",
            "0\n",
            0,
        ),
        (
            "Source: f\nBuild-Depends: zlib1g | dpkg-build-api(= 1)\n",
            "1\n",
            0,
        ),
        (
            "Source: f\nBuild-Depends: dpkg-build-api:any(= 1)\n",
            "1\n",
            0,
        ),
        (
            "Source: f\nBuild-Depends-Indep: dpkg-build-api(= 1)\n",
            "1\n",
            0,
        ),
        ("Source: f\nbuild-depends: dpkg-build-api(= 1)\n", "1\n", 0),
        (
            "Source: f\nBuild-Depends: dpkg-build-api\n (= 1)\n",
            "1\n",
            0,
        ),
        // errors
        ("Source: f\nBuild-Depends: dpkg-build-api(>= 1)\n", "", 25),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 1), dpkg-build-api(= 0)\n",
            "",
            25,
        ),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 1), dpkg-build-api(= 1.0)\n",
            "",
            25,
        ),
        ("Source: f\nBuild-Depends: dpkg-build-api(= 2)\n", "", 25),
        ("Source: f\nBuild-Depends: dpkg-build-api(= x)\n", "", 25),
        ("Package: f\nBuild-Depends: x\n", "", 25),
        ("Source: f\n\nPackage: g\nBuild-Depends: x\n", "", 25),
        ("bad line\n", "", 25),
        (" Source: f\n", "", 25),
        ("Source: f\nBuild-Depends: a\nBuild-Depends: b\n", "", 25),
        (
            "Source: f\nBuild-Depends: dpkg-build-api(= 1) [*-amd64]\n",
            "",
            25,
        ),
    ];
    for (i, (control, expected_out, expected_rc)) in cases.iter().enumerate() {
        let (out, err, rc) = run(control, &[]);
        assert_eq!(rc, *expected_rc, "case {i} control={control:?} err={err}");
        if expected_out.is_empty() {
            assert!(err.contains("error:"), "case {i} err={err}");
        } else {
            assert_eq!(out, *expected_out, "case {i} control={control:?}");
        }
    }
}

#[test]
fn warnings_discard_deps() {
    // unparseable dep -> warning, whole dep list discarded -> 0
    let (out, err, rc) = run(
        "Source: f\nBuild-Depends: !!!, dpkg-build-api(= 1), dpkg-build-api(= 0)\n",
        &[],
    );
    assert_eq!(rc, 0);
    assert_eq!(out, "0\n");
    assert!(err.contains("can't parse dependency"));
}

#[test]
fn cli_surface() {
    let (out, err, rc) = run("", &["--help"]);
    assert_eq!(rc, 0);
    assert!(out.starts_with("Usage: dpkg-buildapi"));
    assert!(err.is_empty());
    let (_, _err, rc) = run("", &["--version"]);
    assert_eq!(rc, 0);
    let (_, err, rc) = run("", &["--bogus"]);
    assert_eq!(rc, 2);
    assert!(err.contains("unknown option '--bogus'"));
    assert!(err.contains("Use --help for program usage information."));
    let (_, err, rc) = run("", &["foo"]);
    assert_eq!(rc, 2);
    assert!(err.contains("no arguments accepted"));
}
