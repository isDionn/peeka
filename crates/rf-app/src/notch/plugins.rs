//! The plugin pipe's Windows half (ported from the old Peeka's `notch-app/src/plugins.rs`): the named pipe
//! `\\.\pipe\notch-<SID>` with the same name, protocol and per-user DACL (remote clients refused, first instance only),
//! `endpoint.json`, and the client's exe path and signature (information only, shown in the consent window). Every rule
//! lives in `notch_core::plugins::host::Host`, which the Notch keeps on its UI thread; the threads here only move bytes and
//! hand the UI thread [`Event`]s.
//!
//! The pipe is overlapped: a connection's reader and writer wait on the same handle at the same time (a synchronous handle would
//! hold a write until the pending read ends).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;

use notch_core::plugins::consent::Client;
use notch_core::plugins::{MAX_CARD_MESSAGE, pipe};
use parking_lot::Mutex;
use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{ConnectNamedPipe, DisconnectNamedPipe};
use windows::Win32::System::Threading::CreateEventW;

use super::pipe::{Sd, create_with, user_sid};

/// At most this many pipe instances (= open plugin connections) at once.
const MAX_INSTANCES: u32 = 16;
const BUFFER: u32 = 64 * 1024;
/// Lines waiting for a slow plugin; a plugin that stops reading is cut off past this.
const QUEUE: usize = 256;

/// What a connection tells the UI thread, in the order it happened.
pub enum Event {
    Connect(u64, Client),
    Line(u64, Vec<u8>),
    Disconnect(u64),
}

pub enum Msg {
    Line(String),
    Close,
}

/// The open connections' outgoing queues (and pipe handles, to cut off a plugin that does not read).
#[derive(Clone, Default)]
pub struct Conns(Arc<Mutex<HashMap<u64, (SyncSender<Msg>, isize)>>>);

impl Conns {
    /// `Out::Send` / `Out::Close`. A plugin whose queue is full is cut off (its pending write fails, its reader cleans up).
    pub fn send(&self, conn: u64, m: Msg) {
        let mut conns = self.0.lock();
        let Some((tx, h)) = conns.get(&conn) else { return };
        if tx.try_send(m).is_err() {
            // SAFETY: the handle stays open while it is in the map (the reader removes it before closing it), and the lock is held.
            let _ = unsafe { DisconnectNamedPipe(HANDLE(*h as *mut _)) };
            conns.remove(&conn);
        }
    }
}

/// Serves the plugin pipe on threads of its own. Returns the pipe's name (for `endpoint.json`), or None when it could not
/// be made: the user's identity is unreadable or another program holds the name.
pub fn serve(conns: Conns, on: impl Fn(Event) + Send + Sync + 'static) -> Option<String> {
    let sid = user_sid()?;
    let (name, sddl) = (pipe::pipe_name(&sid)?, pipe::sddl(&sid)?);
    let sd = Sd::new(&sddl)?;
    let first = create(&name, &sd, true)?;
    let on = Arc::new(on);
    let served = name.clone();
    std::thread::Builder::new()
        .name("notch-plugin-pipe".into())
        .spawn(move || {
            let (mut listening, mut next) = (Some(first), 1u64);
            loop {
                // all instances busy: wait for one to close
                let Some(h) = listening.take().or_else(|| create(&name, &sd, false)) else {
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                };
                if !connect(h) {
                    close(h);
                    continue;
                }
                let (id, conns, on) = (next, conns.clone(), on.clone());
                next += 1;
                std::thread::spawn(move || connection(h, id, conns, &*on));
            }
        })
        .ok()?;
    Some(served)
}

fn create(name: &str, sd: &Sd, first: bool) -> Option<isize> {
    create_with(name, sd, first, true, MAX_INSTANCES, BUFFER).map(|h| h.0 as isize)
}

fn close(h: isize) {
    // SAFETY: our own pipe handle, closed once.
    unsafe {
        let _ = DisconnectNamedPipe(HANDLE(h as *mut _));
        let _ = CloseHandle(HANDLE(h as *mut _));
    }
}

/// An event for one overlapped operation at a time, closed on drop.
struct Ev(HANDLE);

impl Ev {
    fn new() -> Option<Self> {
        // SAFETY: a fresh manual-reset event, closed in Drop.
        unsafe { CreateEventW(None, true, false, None) }.ok().map(Self)
    }

    fn overlapped(&self) -> OVERLAPPED {
        OVERLAPPED { hEvent: self.0, ..Default::default() }
    }
}

impl Drop for Ev {
    fn drop(&mut self) {
        // SAFETY: created by CreateEventW, closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Waits for an overlapped call to finish; the bytes it moved, or None when it failed.
fn finish(h: isize, ov: &OVERLAPPED, started: windows::core::Result<()>) -> Option<usize> {
    match started {
        Ok(()) => {}
        Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {}
        Err(_) => return None,
    }
    let mut n = 0u32;
    // SAFETY: `ov` is the live OVERLAPPED of the call on `h`; waiting keeps both alive until it ends.
    unsafe { GetOverlappedResult(HANDLE(h as *mut _), ov, &mut n, true) }.ok()?;
    Some(n as usize)
}

/// Waits for a client; one that connected before the call counts too.
fn connect(h: isize) -> bool {
    let Some(ev) = Ev::new() else { return false };
    let mut ov = ev.overlapped();
    // SAFETY: `ov` outlives the wait in `finish`.
    match unsafe { ConnectNamedPipe(HANDLE(h as *mut _), Some(&mut ov)) } {
        Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => true,
        r => finish(h, &ov, r).is_some(),
    }
}

fn read(h: isize, ev: &Ev, buf: &mut [u8]) -> Option<usize> {
    let mut ov = ev.overlapped();
    // SAFETY: `buf` and `ov` outlive the wait in `finish`.
    let r = unsafe { ReadFile(HANDLE(h as *mut _), Some(buf), None, Some(&mut ov)) };
    finish(h, &ov, r).filter(|n| *n > 0)
}

fn write_all(h: isize, ev: &Ev, mut rest: &[u8]) -> bool {
    while !rest.is_empty() {
        let mut ov = ev.overlapped();
        // SAFETY: `rest` and `ov` outlive the wait in `finish`.
        let r = unsafe { WriteFile(HANDLE(h as *mut _), Some(rest), None, Some(&mut ov)) };
        match finish(h, &ov, r) {
            Some(n) if n > 0 => rest = &rest[n..],
            _ => return false,
        }
    }
    true
}

fn writer(h: isize, rx: Receiver<Msg>) {
    let Some(ev) = Ev::new() else { return };
    while let Ok(m) = rx.recv() {
        match m {
            Msg::Line(l) if write_all(h, &ev, format!("{l}\n").as_bytes()) => {}
            _ => break,
        }
    }
    // SAFETY: the reader closes the handle only after joining this thread.
    let _ = unsafe { DisconnectNamedPipe(HANDLE(h as *mut _)) }; // the reader's next read fails and it cleans up
}

/// One plugin: its lines go to `on` (framing as the old Peeka: `\n`, an optional `\r`, empty lines skipped; past
/// `MAX_CARD_MESSAGE` without a newline the host gets it whole, says "too large" and the connection ends).
fn connection(h: isize, id: u64, conns: Conns, on: &(dyn Fn(Event) + Send + Sync)) {
    let client = win::client(h);
    let (tx, rx) = sync_channel::<Msg>(QUEUE);
    conns.0.lock().insert(id, (tx, h));
    on(Event::Connect(id, client));
    let w = std::thread::spawn(move || writer(h, rx));
    if let Some(ev) = Ev::new() {
        let (mut buf, mut chunk) = (Vec::<u8>::new(), vec![0u8; 16 * 1024]);
        'read: while let Some(n) = read(h, &ev, &mut chunk) {
            buf.extend_from_slice(&chunk[..n]);
            while let Some(i) = buf.iter().position(|b| *b == b'\n') {
                let mut line: Vec<u8> = buf.drain(..=i).collect();
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                if !line.is_empty() {
                    on(Event::Line(id, line));
                }
            }
            if buf.len() > MAX_CARD_MESSAGE {
                on(Event::Line(id, std::mem::take(&mut buf)));
                break 'read;
            }
        }
    }
    conns.0.lock().remove(&id); // the writer's channel ends and it hangs up
    let _ = w.join();
    on(Event::Disconnect(id));
    close(h);
}

/// The client's exe path and its signature.
mod win {
    use notch_core::plugins::consent::{Client, Signature};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
    use windows::Win32::Security::Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW};
    use windows::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE,
        WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
        WinVerifyTrust,
    };
    use windows::Win32::System::Pipes::GetNamedPipeClientProcessId;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::core::{PCWSTR, PWSTR};

    /// The client's exe path (from its pid: spoofable, so shown as "not verified") and its Authenticode status.
    pub fn client(pipe: isize) -> Client {
        let mut pid = 0u32;
        // SAFETY: `pipe` is a live pipe handle held by the caller for the whole call.
        if unsafe { GetNamedPipeClientProcessId(HANDLE(pipe as *mut _), &mut pid) }.is_err() {
            return Client::default();
        }
        let Some(exe) = exe_of(pid) else { return Client::default() };
        let signature = signature(&exe);
        Client { exe: Some(exe), signature }
    }

    fn exe_of(pid: u32) -> Option<String> {
        // SAFETY: the process handle is closed before returning; `buf` outlives the call and `len` is its size.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(h);
            r.ok()?;
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// `WinVerifyTrust` on the file (no UI, no network: cached revocation only), then the signer's display name.
    /// shortcut: catalog-signed system binaries count as unsigned (no catalog lookup); plugins ship embedded signatures.
    fn signature(path: &str) -> Signature {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut file = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(wide.as_ptr()), ..Default::default() };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let no_ui = HWND(-1isize as *mut _);
        // SAFETY: `file`, `wide` and `data` live until the CLOSE call below, which frees the state VERIFY made.
        unsafe {
            let status = WinVerifyTrust(no_ui, &mut action, (&mut data as *mut WINTRUST_DATA).cast());
            let out = if status == 0 { Signature::Signed { by: signer(&data).unwrap_or_else(|| "bilinmeyen imzalayan".into()) } } else { Signature::Unsigned };
            data.dwStateAction = WTD_STATEACTION_CLOSE;
            let _ = WinVerifyTrust(no_ui, &mut action, (&mut data as *mut WINTRUST_DATA).cast());
            out
        }
    }

    /// # Safety
    /// `data` must hold the state of a successful `WTD_STATEACTION_VERIFY` that has not been closed yet.
    unsafe fn signer(data: &WINTRUST_DATA) -> Option<String> {
        // SAFETY: per the contract above every pointer here belongs to that live state.
        unsafe {
            let prov = WTHelperProvDataFromStateData(data.hWVTStateData);
            if prov.is_null() {
                return None;
            }
            let sgnr = WTHelperGetProvSignerFromChain(prov, 0, false, 0);
            if sgnr.is_null() || (*sgnr).csCertChain == 0 || (*sgnr).pasCertChain.is_null() {
                return None;
            }
            let cert = (*(*sgnr).pasCertChain).pCert;
            let mut name = [0u16; 256];
            let n = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut name)) as usize;
            (n > 1).then(|| String::from_utf16_lossy(&name[..n - 1]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notch_core::plugins::consent::Signature;
    use std::io::{BufRead, Write};

    fn unique_name() -> String {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        format!(r"\\.\pipe\notch-test-{}-{t}", std::process::id())
    }

    fn sd() -> Sd {
        Sd::new(&pipe::sddl(&user_sid().expect("own SID")).expect("sddl")).expect("descriptor")
    }

    /// The first instance claims the name: a program that already holds it (squatter) makes our first create fail, and two "first"
    /// creates never both succeed. Our own further instances still work.
    #[test]
    fn only_the_first_pipe_instance_can_claim_the_name() {
        let (name, sd) = (unique_name(), sd());
        let squatter = create(&name, &sd, false).expect("a plain instance");
        assert!(create(&name, &sd, true).is_none(), "the name is already held: ours must not be the first");
        close(squatter);
        let name = unique_name();
        let first = create(&name, &sd, true).expect("nobody holds the name");
        assert!(create(&name, &sd, true).is_none(), "a second first instance is refused");
        let more = create(&name, &sd, false).expect("further instances of the same server work");
        close(first);
        close(more);
    }

    /// A connected client is looked up by pid: its exe path comes back (this test binary), and a test binary is not
    /// Authenticode-signed. A handle that is no pipe gives "Windows did not say".
    #[test]
    fn the_client_exe_and_signature_come_from_windows_and_a_bad_handle_says_nothing() {
        let (name, sd) = (unique_name(), sd());
        let server = create(&name, &sd, true).expect("server");
        let client_end = std::fs::OpenOptions::new().read(true).write(true).open(&name).expect("client connects");
        assert!(connect(server), "a client that connected first counts");
        let client = win::client(server);
        drop(client_end);
        close(server);
        let exe = client.exe.expect("exe path of the connecting process");
        let own = std::env::current_exe().unwrap();
        assert_eq!(std::path::Path::new(&exe).file_name().map(|n| n.to_ascii_lowercase()), own.file_name().map(|n| n.to_ascii_lowercase()));
        assert_eq!(client.signature, Signature::Unsigned);
        let none = win::client(-1);
        assert_eq!((none.exe, none.signature), (None, Signature::Unknown));
    }

    /// A connection's reader and writer share the handle: the server writes while its read is still waiting (a synchronous handle
    /// would hold the write until the client wrote something), lines are framed, and a closed client ends the connection.
    #[test]
    fn the_server_writes_while_its_read_waits_and_lines_are_framed() {
        let (name, sd) = (unique_name(), sd());
        let server = create(&name, &sd, true).expect("server");
        let mut client = std::fs::OpenOptions::new().read(true).write(true).open(&name).expect("client connects");
        assert!(connect(server));
        let conns = Conns::default();
        let (tx, rx) = std::sync::mpsc::channel::<Event>();
        let c = conns.clone();
        let tx = Mutex::new(tx);
        let t = std::thread::spawn(move || connection(server, 7, c, &move |e| { let _ = tx.lock().send(e); }));
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Event::Connect(7, _))));
        std::thread::sleep(Duration::from_millis(100)); // the reader is now waiting
        conns.send(7, Msg::Line("{\"hello\":1}".into()));
        let mut got = String::new();
        std::io::BufReader::new(client.try_clone().unwrap()).read_line(&mut got).expect("the line arrives while the read waits");
        assert_eq!(got, "{\"hello\":1}\n");
        client.write_all(b"one\r\n\ntwo\n").unwrap();
        let lines: Vec<Vec<u8>> = (0..2).map(|_| match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Event::Line(7, l)) => l,
            _ => panic!("a line"),
        }).collect();
        assert_eq!(lines, [b"one".to_vec(), b"two".to_vec()]);
        drop(client);
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Event::Disconnect(7))));
        t.join().unwrap();
        assert!(conns.0.lock().is_empty());
    }
}
