//! Integration tests for dpkg-buildapi.

use sigmaos_dpkg_buildapi as ba;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);
static EXEC_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
    // LAST_ERRNO/USE_COLOR are process-global; serialize executions so
    // parallel tests cannot corrupt each other's perl-$! exit status.
    let _guard = EXEC_LOCK.lock().unwrap();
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

#[test]
fn env_var_dpkg_build_api_overrides_control() {
    // Arrange: use the actual binary so we can set a clean env without
    // affecting parallel tests (std::env::set_var is not thread-safe).
    let bin = env!("CARGO_BIN_EXE_dpkg-buildapi");
    let (dir, carg) = fixture("Source: f\n");
    // Act: control says level 0, but env overrides to 1
    let out = std::process::Command::new(bin)
        .arg(&carg)
        .env("DPKG_BUILD_API", "1")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    // Assert
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "1\n");
}

#[test]
fn env_var_dpkg_build_api_invalid_value_exits_nonzero() {
    // Arrange: use the binary with an out-of-range DPKG_BUILD_API value
    let bin = env!("CARGO_BIN_EXE_dpkg-buildapi");
    let (dir, carg) = fixture("Source: f\n");
    // Act
    let out = std::process::Command::new(bin)
        .arg(&carg)
        .env("DPKG_BUILD_API", "99")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    // Assert: invalid level is rejected with a nonzero exit
    assert!(!out.status.success(), "expected nonzero exit for level 99");
    let err_str = String::from_utf8(out.stderr).unwrap();
    assert!(
        err_str.contains("error:"),
        "expected error in stderr: {err_str}"
    );
}

#[test]
fn missing_control_file_exits_nonzero() {
    // Arrange: pass a path to a file that does not exist
    let absent = "/tmp/does-not-exist-bapi-test/control";
    let argv = vec![format!("-c{absent}")];
    let mut out = Vec::new();
    let mut err = Vec::new();
    // Act
    // LAST_ERRNO/USE_COLOR are process-global; serialize executions so
    // parallel tests cannot corrupt each other's perl-$! exit status.
    let _guard = EXEC_LOCK.lock().unwrap();
    let rc = ba::execute(&argv, "dpkg-buildapi", &mut out, &mut err);
    // Assert
    assert_ne!(rc, 0);
    let err_str = String::from_utf8(err).unwrap();
    assert!(err_str.contains("error:"), "expected error: {err_str}");
}

#[test]
fn version_output_contains_dpkg_buildapi() {
    // Arrange + Act
    let (out, _err, rc) = run("", &["--version"]);
    // Assert
    assert_eq!(rc, 0);
    assert!(
        out.contains("dpkg-buildapi"),
        "version should mention dpkg-buildapi: {out}"
    );
}
