//! One saved command, run hidden; stdout and stderr go to a file (a grandchild holding a pipe open could stall a read).

/// What it printed (the last `MAX` characters) and whether it ended well.
pub struct Ran {
    pub ok: bool,
    pub output: String,
}

const MAX: usize = 4000;

#[cfg(windows)]
pub fn run(
    line: &str,
    dir: &std::path::Path,
    out: &std::path::Path,
    limit: std::time::Duration,
) -> std::io::Result<Ran> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system = |exe| {
        std::env::var_os("SystemRoot")
            .map(|root| std::path::PathBuf::from(root).join("System32").join(exe))
            .ok_or_else(|| std::io::Error::other("no system folder"))
    };
    let file = std::fs::File::create(out)?;
    // chcp 65001: the output is read as UTF-8; `/s` strips only the outer quotes, so the line's own quotes stay.
    let mut child = Command::new(system("cmd.exe")?)
        .raw_arg(format!("/d /s /c \"chcp 65001>nul & {line}\""))
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(file)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if start.elapsed() > limit {
            // the whole tree: killing cmd alone would leave what it started
            let _ = Command::new(system("taskkill.exe")?)
                .args(["/T", "/F", "/PID", &child.id().to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let text = String::from_utf8_lossy(&std::fs::read(out)?).replace('\r', "");
    let _ = std::fs::remove_file(out);
    let skip = text.chars().count().saturating_sub(MAX);
    let mut output: String = text.chars().skip(skip).collect();
    if status.is_none() {
        output.push_str("\nStopped: it ran for too long.");
    }
    Ok(Ran {
        ok: status.is_some_and(|s| s.success()),
        output,
    })
}

#[cfg(not(windows))]
pub fn run(
    _line: &str,
    _dir: &std::path::Path,
    _out: &std::path::Path,
    _limit: std::time::Duration,
) -> std::io::Result<Ran> {
    Err(std::io::Error::other("Windows only"))
}

#[cfg(all(test, windows))]
#[test]
fn captures_output_and_stops_a_command_that_runs_too_long() {
    let tmp = std::env::temp_dir();
    let out = tmp.join(format!("peeka-runner-{}.txt", std::process::id()));
    let s = std::time::Duration::from_secs;
    let ran = run("echo \"a b\" && exit /b 3", &tmp, &out, s(10)).unwrap();
    assert_eq!((ran.ok, ran.output.trim()), (false, "\"a b\""));
    let ran = run("ping -n 20 127.0.0.1 >nul", &tmp, &out, s(1)).unwrap();
    assert!(!ran.ok && ran.output.contains("too long"));
}
