#![forbid(unsafe_code)]

//! dpkg-buildapi CLI — drop-in compatible with the reference tool.

use sigmaos_dpkg_buildapi as ba;
use std::process::ExitCode;

fn main() -> ExitCode {
    let prog = std::env::args()
        .next()
        .and_then(|a| {
            std::path::Path::new(&a)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| ba::PROG.to_string());
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    ExitCode::from(ba::execute(&args, &prog, &mut out, &mut err) as u8)
}
