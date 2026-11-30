//! Sending items to the Recycle Bin in one rename each, the way the bin stores them, instead of through the shell's engine.
//!
//! WHY: Windows' engine handles a folder file by file (it measures, checks and notes every one), so 20,000 files took 47 s in
//! File Explorer and in rustyfiles alike, where another file manager (Arke) takes 0.2 s. On an NTFS drive the bin is a folder,
//! `X:\$Recycle.Bin\<user's SID>`: a recycled item is the item itself renamed to `$R<6 characters><extension>` there, next to a
//! small `$I<same>` file that says where it came from, when, and how big it is. A rename within the drive is one step for a whole
//! folder. The items are then the bin's like any other: Explorer lists them, restores them, and empties them, and our own undo
//! finds them by that `$R` path (`undo.rs`).
//!
//! Taken only where nothing can go differently than with the shell's engine; everything else is left to it (the caller passes
//! what is returned): a fixed NTFS drive, a bin folder that Windows has already made for this user, the bin switched on, and room
//! for the items in the bin's maximum size (when it would overflow, Windows decides what to drop, as it always does). An item that
//! cannot be renamed (a file in use) is left to the engine too, which says why.
//!
//! The `$I` format (version 2, Windows 10 and later): 8 bytes version (2), 8 bytes size in bytes, 8 bytes deletion time (FILETIME,
//! UTC), 4 bytes the path's length in UTF-16 units with its ending NUL, then the path in UTF-16 with that NUL.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use windows::Win32::Storage::FileSystem::{GetVolumeInformationW, MOVE_FILE_FLAGS, MoveFileExW};
use windows::core::PCWSTR;

use crate::fileops::Tracker;
use crate::wide::{long_path, wide};

/// The `$I` file's content for an item of `size` bytes that came from `original`, recycled at `deleted` (FILETIME).
pub fn info_bytes(size: u64, deleted: u64, original: &str) -> Vec<u8> {
    let path: Vec<u16> = original.encode_utf16().chain(std::iter::once(0)).collect();
    let mut b = Vec::with_capacity(28 + path.len() * 2);
    b.extend_from_slice(&2u64.to_le_bytes());
    b.extend_from_slice(&size.to_le_bytes());
    b.extend_from_slice(&deleted.to_le_bytes());
    b.extend_from_slice(&(path.len() as u32).to_le_bytes());
    for u in path {
        b.extend_from_slice(&u.to_le_bytes());
    }
    b
}

/// The name an item gets in the bin, from six characters: `$R` + them + the item's extension (as Windows names them; a folder
/// with a dot in its name keeps that "extension" too).
pub fn bin_names(item: &Path, six: &str) -> (String, String) {
    let ext = item.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (format!("$R{six}{ext}"), format!("$I{six}{ext}"))
}

/// Six characters of the bin's alphabet (A-Z, 0-9) from a number.
fn six_of(mut n: u64) -> String {
    const A: &[u8; 36] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    (0..6)
        .map(|_| {
            let c = A[(n % 36) as usize] as char;
            n /= 36;
            c
        })
        .collect()
}

/// Bytes in a file or a folder and everything under it (links and junctions are not followed: their targets are not moved).
fn size_of(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if !m.is_dir() {
        return m.len();
    }
    let mut total = 0;
    let mut stack = vec![p.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            // (on Windows the entry's metadata comes from the directory listing itself: no extra call per file)
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() && !m.file_type().is_symlink() {
                stack.push(e.path());
            } else {
                total += m.len();
            }
        }
    }
    total
}

/// `X:\` of a plain drive-letter path, `None` for anything else (a share, a device path).
fn drive_root(p: &Path) -> Option<String> {
    let s = p.to_string_lossy();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then(|| format!("{}:\\", (b[0] as char).to_ascii_uppercase()))
}

fn is_ntfs(root: &str) -> bool {
    let w = wide(root);
    let mut fs = [0u16; 32];
    unsafe { GetVolumeInformationW(PCWSTR(w.as_ptr()), None, None, None, None, Some(&mut fs)) }.is_ok()
        && String::from_utf16_lossy(&fs[..fs.iter().position(|&c| c == 0).unwrap_or(0)]).eq_ignore_ascii_case("NTFS")
}

/// Bytes already in the bin of the drive `root`.
fn bin_size(root: &str) -> Option<u64> {
    use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    let w = wide(root);
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(PCWSTR(w.as_ptr()), &mut info) }.ok()?;
    Some(info.i64Size.max(0) as u64)
}

fn now_filetime() -> u64 {
    let f = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

/// Whether `p` is a link or junction (a reparse point), not a plain folder.
fn is_reparse(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(p).map_or(true, |m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
}

/// Whether a bin folder's owner (`owner`, a SID string) is the user it belongs to (`user`), the system or the Administrators group:
/// what Windows sets. An unknown owner is refused.
fn owned_by_user_or_system(owner: Option<&str>, user: &str) -> bool {
    matches!(owner, Some(o) if o.eq_ignore_ascii_case(user) || o == "S-1-5-18" || o == "S-1-5-32-544")
}

/// Sends what it can of `paths` to the Recycle Bin by renaming (see the module notes) and returns the rest, for the shell's engine.
/// Each item done is added to `tracker.results` as (original, its `$R` path), as the engine does. Nothing at all is done (all of
/// `paths` come back) when the drive or the bin is not one this way is sure for.
pub fn recycle(paths: &[PathBuf], tracker: &Arc<Tracker>) -> Vec<PathBuf> {
    let all = || paths.to_vec();
    let Some(root) = paths.first().and_then(|p| drive_root(p)) else { return all() };
    if paths.iter().any(|p| drive_root(p).as_deref() != Some(root.as_str())) || !crate::organize::on_fixed_drive(Path::new(&root)) || !is_ntfs(&root) {
        return all();
    }
    let Some(sid) = crate::dock::startuser::current_sid() else { return all() };
    let bin = PathBuf::from(format!(r"{root}$Recycle.Bin\{sid}"));
    if !bin.is_dir() {
        // (Windows makes it, with its own permissions, the first time something is recycled: that time the engine does it)
        return all();
    }
    // The bin must be the one Windows made for this user: neither it nor `$Recycle.Bin` a link to elsewhere, and owned by this user
    // (or the system). A private security report: another local user who made or replaced that folder first
    // would have had the recycled items renamed into a folder they control. Otherwise everything goes the shell's way.
    let top = PathBuf::from(format!(r"{root}$Recycle.Bin"));
    if is_reparse(&top) || is_reparse(&bin) || !owned_by_user_or_system(crate::security::owner_sid(&bin).as_deref(), &sid) {
        log::warn!("recycle: the Recycle Bin folder of {root} is not the one Windows makes; the shell's engine recycles");
        return all();
    }
    let bin_lower = PathBuf::from(format!(r"{root}$recycle.bin")).to_string_lossy().to_lowercase();
    if paths.iter().any(|p| p.to_string_lossy().to_lowercase().starts_with(&bin_lower) || p.parent().is_none()) {
        return all();
    }
    let sizes: Vec<u64> = paths.iter().map(|p| size_of(p)).collect();
    let settings = crate::organize::bin_settings(Path::new(&root));
    let Some(already) = bin_size(&root) else { return all() };
    if !crate::organize::bin_accepts(settings, already + sizes.iter().sum::<u64>()) {
        return all();
    }

    let mut rest = Vec::new();
    let deleted = now_filetime();
    let mut seed = deleted ^ (std::process::id() as u64).rotate_left(32);
    for (i, (p, &size)) in paths.iter().zip(&sizes).enumerate() {
        if tracker.cancel.load(Ordering::Relaxed) {
            rest.extend_from_slice(&paths[i..]);
            break;
        }
        (tracker.on_progress)(paths.len() as u32, i as u32, p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let original = p.to_string_lossy();
        let original = original.strip_prefix(r"\\?\").unwrap_or(&original).to_string();
        match recycle_one(p, &original, size, deleted, &bin, &mut seed) {
            Some(r) => {
                notify_gone(p, r.is_dir);
                tracker.results.lock().unwrap().push((p.clone(), r.path));
            }
            None => rest.push(p.clone()),
        }
    }
    (tracker.on_progress)(paths.len() as u32, (paths.len() - rest.len()) as u32, None);
    if rest.len() < paths.len() {
        notify_bin();
    }
    rest
}

struct Done {
    path: PathBuf,
    is_dir: bool,
}

/// One item: its `$I` written first, then the item renamed to its `$R` name; when the rename fails the `$I` goes again and
/// `None` says the engine is to try.
fn recycle_one(p: &Path, original: &str, size: u64, deleted: u64, bin: &Path, seed: &mut u64) -> Option<Done> {
    let is_dir = std::fs::symlink_metadata(p).ok()?.is_dir();
    for _ in 0..20 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let (r, i) = bin_names(p, &six_of(*seed >> 16));
        let (r, i) = (bin.join(r), bin.join(i));
        if r.exists() || i.exists() {
            continue;
        }
        // (create_new: never over another item's record)
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&i).ok()?;
        if std::io::Write::write_all(&mut f, &info_bytes(size, deleted, original)).is_err() {
            drop(f);
            let _ = std::fs::remove_file(&i);
            return None;
        }
        drop(f);
        let (from, to) = (long_path(p), long_path(&r));
        // (no flags: a rename on the same drive, never over something, never a copy)
        if unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), MOVE_FILE_FLAGS(0)) }.is_ok() {
            return Some(Done { path: r, is_dir });
        }
        let _ = std::fs::remove_file(&i);
        return None;
    }
    None
}

/// `SHUpdateRecycleBinIcon`: Windows looks at the bins again and sets the bin's full / empty state, which the desktop's icon and
/// the bin's "Empty Recycle Bin" command read. The shell's own recycle calls it. shell32.dll exports it by name, but neither the
/// `windows` crate nor the SDK's shell32.lib has it, so it is looked up at run time.
fn update_bin_icon() {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows::core::{s, w};
    unsafe {
        let module = GetModuleHandleW(w!("shell32.dll")).or_else(|_| LoadLibraryW(w!("shell32.dll")));
        let Ok(module) = module else { return };
        if let Some(f) = GetProcAddress(module, s!("SHUpdateRecycleBinIcon")) {
            let f: unsafe extern "system" fn() = std::mem::transmute(f);
            f();
        }
    }
}

/// Tells the Recycle Bin's views and its icon (desktop, sidebar) that items came in or went out. Without the icon update File
/// Explorer kept showing an empty bin, with "Empty Recycle Bin" greyed out, after items had come in our way while it was empty
/// (Reddit, 2026-11-30: the change notifications alone did not do it).
pub(crate) fn notify_bin() {
    update_bin_icon();
    use windows::Win32::UI::Shell::{FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, SHCNE_UPDATEDIR, SHCNE_UPDATEITEM, SHCNF_IDLIST, SHChangeNotify, SHGetKnownFolderIDList};
    if let Ok(pidl) = unsafe { SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT.0 as u32, None) } {
        unsafe {
            SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_IDLIST, Some(pidl as *const _), None);
            SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_IDLIST, Some(pidl as *const _), None);
            windows::Win32::System::Com::CoTaskMemFree(Some(pidl as *const _));
        }
    }
}

/// Tells open folder windows (Explorer's, the desktop) that the item is gone, as the engine does.
fn notify_gone(p: &Path, is_dir: bool) {
    use windows::Win32::UI::Shell::{SHCNE_DELETE, SHCNE_RMDIR, SHCNF_PATHW, SHChangeNotify};
    let w = wide(p);
    unsafe { SHChangeNotify(if is_dir { SHCNE_RMDIR } else { SHCNE_DELETE }, SHCNF_PATHW, Some(w.as_ptr().cast()), None) };
}

#[cfg(test)]
mod tests {
    /// Reddit, 2026-11-30: after the icon update the bin's state in the registry (which the desktop icon and "Empty Recycle Bin"
    /// follow) is what Windows' own count says: full when it holds something, empty when not.
    #[test]
    fn the_bins_icon_state_follows_its_content_after_an_update() {
        use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
        super::update_bin_icon();
        let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        unsafe { SHQueryRecycleBinW(windows::core::PCWSTR::null(), &mut q) }.unwrap();
        let key = windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon")
            .unwrap();
        let (now, full, empty) = (key.get_string("").unwrap(), key.get_string("full").unwrap(), key.get_string("empty").unwrap());
        assert_eq!(now.to_lowercase(), if q.i64NumItems > 0 { full } else { empty }.to_lowercase(), "{} items", q.i64NumItems);
    }

    /// a private security report: only a bin owned by its user (or the system) is used directly.
    #[test]
    fn only_a_bin_of_the_user_or_the_system_is_used() {
        let me = "S-1-5-21-1-2-3-1001";
        assert!(super::owned_by_user_or_system(Some(me), me));
        assert!(super::owned_by_user_or_system(Some("S-1-5-18"), me));
        assert!(super::owned_by_user_or_system(Some("S-1-5-32-544"), me));
        assert!(!super::owned_by_user_or_system(Some("S-1-5-21-1-2-3-1002"), me), "another user's folder");
        assert!(!super::owned_by_user_or_system(None, me), "an owner that cannot be read");
    }

    /// This user's own bin on the system drive passes the checks (when it exists).
    #[test]
    fn this_users_own_bin_passes() {
        let Some(sid) = crate::dock::startuser::current_sid() else { return };
        let bin = std::path::PathBuf::from(format!(r"C:\$Recycle.Bin\{sid}"));
        if !bin.is_dir() {
            return;
        }
        assert!(!super::is_reparse(&bin) && !super::is_reparse(std::path::Path::new(r"C:\$Recycle.Bin")));
        assert!(super::owned_by_user_or_system(crate::security::owner_sid(&bin).as_deref(), &sid), "{:?}", crate::security::owner_sid(&bin));
    }

    use super::*;

    /// The record as Windows writes it: version 2, the size, the time, the length with the NUL, the path with the NUL.
    #[test]
    fn the_record_is_windows_own_format() {
        let b = info_bytes(1234, 0x01DB_0000_0000_0001, r"C:\a\ğ.txt");
        assert_eq!(&b[0..8], &2u64.to_le_bytes());
        assert_eq!(&b[8..16], &1234u64.to_le_bytes());
        assert_eq!(&b[16..24], &0x01DB_0000_0000_0001u64.to_le_bytes());
        let n = u32::from_le_bytes(b[24..28].try_into().unwrap()) as usize;
        assert_eq!(n, r"C:\a\ğ.txt".encode_utf16().count() + 1);
        assert_eq!(b.len(), 28 + n * 2);
        let units: Vec<u16> = b[28..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(String::from_utf16(&units[..n - 1]).unwrap(), r"C:\a\ğ.txt");
        assert_eq!(units[n - 1], 0);
    }

    #[test]
    fn names_keep_the_extension() {
        assert_eq!(bin_names(Path::new(r"C:\x\a.tar.gz"), "ABC123"), ("$RABC123.gz".into(), "$IABC123.gz".into()));
        assert_eq!(bin_names(Path::new(r"C:\x\folder"), "ABC123"), ("$RABC123".into(), "$IABC123".into()));
        let s = six_of(u64::MAX);
        assert_eq!(s.len(), 6);
        assert!(s.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    }

    #[test]
    fn only_drive_letter_paths() {
        assert_eq!(drive_root(Path::new(r"c:\a")), Some(r"C:\".into()));
        assert_eq!(drive_root(Path::new(r"\\?\D:\a")), Some(r"D:\".into()));
        assert_eq!(drive_root(Path::new(r"\\server\share\a")), None);
    }

    /// A folder of files goes to the real bin and comes back with Windows' own restore. Changes the user's Recycle Bin (one
    /// test folder in, then out again): run by hand,
    /// `cargo test -p rf-win --lib fastrecycle::tests::round_trip -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn round_trip() {
        let dir = std::env::current_dir().unwrap().join("target").join(format!("rf-fastrecycle-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        for i in 0..2000 {
            std::fs::write(dir.join("inner").join(format!("f{i}.txt")), format!("file {i}")).unwrap();
        }
        let tracker = Arc::new(Tracker::new(Box::new(|_, _, _| {}), Default::default()));
        let t = std::time::Instant::now();
        let rest = recycle(std::slice::from_ref(&dir), &tracker);
        eprintln!("2000 files recycled in {:?}, left to the engine: {rest:?}", t.elapsed());
        assert!(rest.is_empty(), "the drive of target\\ should take the fast way");
        assert!(!dir.exists());
        let bin_path = tracker.results.lock().unwrap()[0].1.clone();
        let item = crate::recycle::list().unwrap().into_iter().find(|it| it.parsing_path.eq_ignore_ascii_case(&bin_path.to_string_lossy()));
        let item = item.expect("Windows lists the item");
        eprintln!("listed by Windows: {} from {} ({} bytes)", item.name, item.original_location, item.size);
        crate::recycle::restore(&[item]).unwrap();
        assert!(dir.join("inner").join("f1999.txt").is_file(), "restored by Windows");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
