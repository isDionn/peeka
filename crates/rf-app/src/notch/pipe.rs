//! The Notch's link to Claude Code, the parts with Windows calls (ported from the old Peeka's `notch-app/src/plugins.rs`):
//!
//! * `peeka.exe --cc-hook [agent [event]]` ([`hook_main`]): run by a coding agent for each hook event. Reads the hook's JSON on
//!   stdin, sends the Notch only the sanitized line `cc_hooks::hook_line` makes, never answers (status only: Claude Code keeps its
//!   own prompt), always exits 0, and a 2 s watchdog ends it whatever happens.
//! * `peeka.exe --cc-statusline [previous]` ([`statusline_main`]): saves Claude Code's two public usage meters to
//!   `<data>/claude-usage.json`, then runs the owner's former status line command with the same input.
//! * [`serve_cc`]: the per-user pipe those hook lines arrive on (one line per connection, nothing sent back).
//! * [`rewire`]: hooks an earlier Peeka installed point at its own exe; at the Notch's start they are pointed at this one.
//!
//! Nothing here goes over the network; the pipe refuses remote clients and other users (its DACL).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use notch_core::plugins::{cc_hooks, pipe, usage};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::{HSTRING, PWSTR};

/// A hook line is ~100 bytes; anything past this is not one.
const LINE_MAX: usize = 1024;
/// At most this many hook connections are read at once; more are hung up on at once.
const READERS_MAX: usize = 16;

/// Handles `--cc-hook` and `--cc-statusline` and exits; returns for every other start. First thing in `main`: a hook must not
/// wait for an older copy, forward itself to the running app or open anything.
pub fn early_main() {
    match std::env::args().nth(1).as_deref() {
        Some(a) if a == cc_hooks::HOOK_ARG => hook_main(),
        Some(cc_hooks::STATUSLINE_ARG) => statusline_main(),
        _ => {}
    }
}

fn hook_main() -> ! {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(2));
        std::process::exit(0);
    });
    let send = || -> Option<()> {
        use std::io::{Read, Write};
        let mut raw = Vec::new();
        std::io::stdin().lock().take(4 * 1024 * 1024).read_to_end(&mut raw).ok()?;
        let dir = notch_core::data_dir();
        let salt = dir.as_ref().and_then(|d| cc_hooks::salt(&d.join("cc-salt.bin")));
        let diffs = dir.as_ref().map(|d| d.join("cc-diff"));
        let args: Vec<String> = std::env::args().skip(2).collect();
        let agent = match args.first() {
            None => &cc_hooks::CLAUDE,
            Some(id) => cc_hooks::agent(id)?,
        };
        let mut raw: serde_json::Value = serde_json::from_slice(&raw).ok()?;
        if let (Some(ev), Some(o)) = (args.get(1), raw.as_object_mut()) {
            o.entry("hook_event_name").or_insert_with(|| ev.as_str().into());
        }
        let mut line = cc_hooks::hook_line(agent, &raw, salt.as_deref(), diffs.as_deref())?;
        drop(raw); // the prompt, the command, the output: gone before anything is sent
        if agent.id == "claude" {
            line["origin"] = cc_hooks::origin(|k| std::env::var(k).ok()).into();
        }
        let me = user_sid()?;
        let mut pipe = std::fs::OpenOptions::new().read(true).write(true).open(pipe::cc_pipe_name(&me)?).ok()?;
        // the pipe's server must run as this user (a squatter that took the name first gets nothing)
        if server_sid(std::os::windows::io::AsRawHandle::as_raw_handle(&pipe) as isize)? != me {
            return None;
        }
        pipe.write_all(format!("{line}\n").as_bytes()).ok()?;
        // wait for the Notch to hang up (it has read the line); the watchdog caps it
        let _ = pipe.read(&mut [0u8; 1]);
        Some(())
    };
    let _ = send();
    std::process::exit(0)
}

fn statusline_main() -> ! {
    use std::io::{Read, Write};
    let mut raw = Vec::new();
    let _ = std::io::stdin().lock().take(4 * 1024 * 1024).read_to_end(&mut raw);
    if let (Some(limits), Some(dir)) = (usage::claude_statusline(&raw), notch_core::data_dir()) {
        let _ = std::fs::create_dir_all(&dir);
        let old = std::fs::read(dir.join(USAGE_FILE)).unwrap_or_default();
        if let Ok(bytes) = serde_json::to_vec(&usage::merge_snapshot(&old, limits)) {
            let tmp = dir.join("claude-usage.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(tmp, dir.join(USAGE_FILE));
            }
        }
    }
    let previous = std::env::args().nth(2).and_then(|encoded| {
        use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
        URL_SAFE_NO_PAD.decode(encoded).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    });
    if let Some(command) = previous.and_then(|l| l.get("command").and_then(|v| v.as_str()).map(str::to_owned)) {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        // raw_arg: Rust's own quoting is not cmd's; CREATE_NO_WINDOW: no console flash at every refresh
        if let Ok(mut child) = Command::new("cmd").raw_arg(format!("/C \"{command}\"")).creation_flags(0x0800_0000).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(&raw);
            }
            if let Ok(out) = child.wait_with_output() {
                let _ = std::io::stdout().write_all(&out.stdout);
            }
        }
    }
    std::process::exit(0)
}

/// Where the status line keeps Claude Code's usage meters, in the Notch's data folder.
pub const USAGE_FILE: &str = "claude-usage.json";

/// Serves the hook pipe on threads of its own; each valid-looking line goes to `on_line` (`Host::cc_hook` checks it). False when
/// the pipe could not be made (another program holds its name, or the user's identity is unreadable).
pub fn serve_cc(on_line: impl Fn(Vec<u8>) + Send + Sync + 'static) -> bool {
    let Some(sid) = user_sid() else { return false };
    let (Some(name), Some(sddl)) = (pipe::cc_pipe_name(&sid), pipe::sddl(&sid)) else { return false };
    let Some(sd) = Sd::new(&sddl) else { return false };
    let Some(first) = create(&name, &sd, true).map(|h| h.0 as isize) else { return false };
    let on_line = Arc::new(on_line);
    let busy = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new()
        .name("notch-cc-pipe".into())
        .spawn(move || {
            let mut listening = Some(first);
            loop {
                let Some(pipe) = listening.take().or_else(|| create(&name, &sd, false).map(|h| h.0 as isize)).map(|h| HANDLE(h as *mut _)) else {
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                };
                // SAFETY: a live pipe handle of ours.
                let _ = unsafe { ConnectNamedPipe(pipe, None) };
                if busy.fetch_add(1, Ordering::SeqCst) >= READERS_MAX {
                    busy.fetch_sub(1, Ordering::SeqCst);
                    close(pipe);
                    continue;
                }
                let (raw, cb, busy) = (pipe.0 as isize, on_line.clone(), busy.clone());
                std::thread::spawn(move || {
                    if let Some(line) = read_line(raw) {
                        cb(line);
                    }
                    busy.fetch_sub(1, Ordering::SeqCst);
                });
            }
        })
        .is_ok()
}

/// Reads one line from a connected client and hangs up; a client that stays silent is cut off after 0.5 s.
fn read_line(raw: isize) -> Option<Vec<u8>> {
    let pipe = HANDLE(raw as *mut _);
    let done = Arc::new(AtomicBool::new(false));
    let d = done.clone();
    let watchdog = std::thread::spawn(move || {
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(50));
            if d.load(Ordering::SeqCst) {
                return;
            }
        }
        // SAFETY: the handle is closed only after this thread has been joined.
        let _ = unsafe { DisconnectNamedPipe(HANDLE(raw as *mut _)) };
    });
    let (mut buf, mut chunk) = (Vec::new(), [0u8; 512]);
    let ok = loop {
        let mut n = 0u32;
        // SAFETY: `chunk` and `n` outlive the call; the handle is live until `close` below.
        if unsafe { ReadFile(pipe, Some(&mut chunk), Some(&mut n), None) }.is_err() || n == 0 {
            break buf.contains(&b'\n') || !buf.is_empty();
        }
        buf.extend_from_slice(&chunk[..n as usize]);
        if buf.contains(&b'\n') {
            break true;
        }
        if buf.len() > LINE_MAX {
            break false;
        }
    };
    done.store(true, Ordering::SeqCst);
    let _ = watchdog.join();
    close(pipe);
    ok.then(|| buf.split(|b| *b == b'\n').next().unwrap_or_default().to_vec())
}

fn close(pipe: HANDLE) {
    // SAFETY: our own pipe handle, closed once.
    unsafe {
        let _ = DisconnectNamedPipe(pipe);
        let _ = CloseHandle(pipe);
    }
}

fn create(name: &str, sd: &Sd, first: bool) -> Option<HANDLE> {
    create_with(name, sd, first, false, PIPE_UNLIMITED_INSTANCES, 4096)
}

/// One instance of a per-user pipe: byte mode, remote clients refused; `first` claims the name (fails when anyone holds it).
/// `overlapped`: reads and writes can wait at the same time on separate threads (the plugin pipe).
pub(super) fn create_with(name: &str, sd: &Sd, first: bool, overlapped: bool, instances: u32, buffer: u32) -> Option<HANDLE> {
    let attrs = sd.attributes();
    let mut mode = PIPE_ACCESS_DUPLEX;
    if first {
        mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    if overlapped {
        mode |= FILE_FLAG_OVERLAPPED;
    }
    // SAFETY: `attrs` points at `sd`, alive for the call.
    let h = unsafe { CreateNamedPipeW(&HSTRING::from(name), mode, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, instances, buffer, buffer, 0, Some(&attrs)) };
    (!h.is_invalid()).then_some(h)
}

/// Hooks an earlier Peeka (or an earlier place of this one) installed point at that exe: point them at this one. Only an agent whose
/// file already holds Peeka's hooks is touched; nothing is installed where the owner never did. Returns how many were re-pointed.
pub fn rewire(exe: &str) -> usize {
    std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()).map_or(0, |home| rewire_in(std::path::Path::new(&home), exe, |k| std::env::var_os(k)))
}

fn rewire_in(home: &std::path::Path, exe: &str, env: impl Fn(&str) -> Option<std::ffi::OsString>) -> usize {
    cc_hooks::AGENTS
        .iter()
        .filter_map(|a| agent_file(a.id, home, &env).map(|p| (a, p)))
        .filter(|(a, p)| matches!(cc_hooks::file_status(a, p, exe), (true, false)))
        .filter(|(a, p)| match cc_hooks::install(a, p, exe, None) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("notch: could not re-point the {} hooks: {e}", a.name);
                false
            }
        })
        .count()
}

/// Each agent's user-level hook config (the old Peeka's `commands::agent_file`).
fn agent_file(id: &str, home: &std::path::Path, env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<std::path::PathBuf> {
    Some(match id {
        "claude" => env("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()).map_or_else(|| home.join(".claude"), Into::into).join("settings.json"),
        "codex" => home.join(".codex").join("hooks.json"),
        "cursor" => home.join(".cursor").join("hooks.json"),
        "gemini" => home.join(".gemini").join("settings.json"),
        "copilot" => env("COPILOT_HOME").filter(|d| !d.is_empty()).map_or_else(|| home.join(".copilot"), Into::into).join("hooks").join(format!("{}.json", notch_core::brand::EXE_NAME)),
        _ => return None,
    })
}

pub fn user_sid() -> Option<String> {
    // SAFETY: the pseudo handle of the current process needs no closing.
    sid_of(unsafe { GetCurrentProcess() })
}

/// The user SID of the process serving `pipe` (a live handle held by the caller).
fn server_sid(pipe: isize) -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: `pipe` is live for the whole call; the process handle is closed before returning.
    unsafe {
        GetNamedPipeServerProcessId(HANDLE(pipe as *mut _), &mut pid).ok()?;
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let sid = sid_of(h);
        let _ = CloseHandle(h);
        sid
    }
}

fn sid_of(process: HANDLE) -> Option<String> {
    // SAFETY: every out-pointer points at a local alive through the call; the token is closed and the string freed as the API asks.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let mut len = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        let mut buf = vec![0u64; (len as usize).div_ceil(8)]; // u64: TOKEN_USER holds pointers
        let read = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len);
        let _ = CloseHandle(token);
        read.ok()?;
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut s = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut s).ok()?;
        let out = s.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(s.0.cast())));
        out
    }
}

/// The pipe's security descriptor, from `notch_core::plugins::pipe::sddl` (tested there).
pub(super) struct Sd(PSECURITY_DESCRIPTOR);

// SAFETY: immutable after creation and only read by CreateNamedPipeW.
unsafe impl Send for Sd {}

impl Sd {
    pub(super) fn new(sddl: &str) -> Option<Self> {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `sd` receives a LocalAlloc'd descriptor, freed in Drop.
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(sddl), SDDL_REVISION_1, &mut sd, None) }.ok()?;
        Some(Self(sd))
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: self.0.0, bInheritHandle: false.into() }
    }
}

impl Drop for Sd {
    fn drop(&mut self) {
        // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW, freed once.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_agent_has_its_own_hook_file() {
        let home = std::path::Path::new(r"C:\Users\u");
        assert!(agent_file("codex", home, |_| None).unwrap().ends_with(r".codex\hooks.json"));
        assert!(agent_file("gemini", home, |_| None).unwrap().ends_with(r".gemini\settings.json"));
        assert!(agent_file("copilot", home, |_| None).unwrap().to_string_lossy().ends_with(&format!("{}.json", notch_core::brand::EXE_NAME)));
        assert_eq!(agent_file("opencode", home, |_| None), None);
    }

    #[test]
    fn only_hooks_that_point_elsewhere_are_re_pointed() {
        let home = std::env::temp_dir().join(format!("notch-rewire-{}", std::process::id()));
        let codex = home.join(".codex").join("hooks.json");
        std::fs::create_dir_all(codex.parent().unwrap()).unwrap();
        let (old, new) = (r"C:\Old\peeka.exe", r"C:\New\peeka.exe");
        let codex_agent = cc_hooks::agent("codex").unwrap();
        std::fs::write(&codex, "{}").unwrap();
        assert_eq!(rewire_in(&home, new, |_| None), 0, "never installed: left alone");
        cc_hooks::install(codex_agent, &codex, old, None).unwrap();
        assert_eq!(rewire_in(&home, new, |_| None), 1);
        assert_eq!(cc_hooks::file_status(codex_agent, &codex, new), (true, true));
        assert_eq!(rewire_in(&home, new, |_| None), 0, "already current");
        assert!(!home.join(".gemini").exists(), "an agent without a file gets none");
        let _ = std::fs::remove_dir_all(&home);
    }
}
