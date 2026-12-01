//! Local calendar events imported from iCalendar files.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

pub const MAX_ICS_BYTES: usize = 2_000_000;
const MAX_EVENTS: usize = 2000;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub title: String,
    pub location: Option<String>,
    pub day: String,
    pub last: String,
    pub time: Option<String>,
}
#[derive(Debug, Default)]
pub struct Import {
    pub events: Vec<Event>,
    pub repeating: usize,
}
pub fn path(dir: &Path) -> PathBuf {
    dir.join("calendar.json")
}
pub fn load(dir: &Path) -> io::Result<Vec<Event>> {
    crate::storage::load(&path(dir))
}
pub fn save(dir: &Path, events: &[Event]) -> io::Result<()> {
    crate::storage::save(&path(dir), &events)
}

/// All-day events come first. Multi-day events appear on every included day.
pub fn events_on<'a>(events: &'a [Event], day: &str) -> Vec<&'a Event> {
    let mut found: Vec<_> = events
        .iter()
        .filter(|e| e.day.as_str() <= day && day <= e.last.as_str())
        .collect();
    found.sort_by(|a, b| a.time.cmp(&b.time));
    found
}
/// Finds the next upcoming event, including an all-day or ongoing multi-day event.
pub fn next_event<'a>(events: &'a [Event], day: &str, time: &str) -> Option<&'a Event> {
    events
        .iter()
        .filter(|e| {
            e.last.as_str() >= day
                && (e.day.as_str() != day
                    || e.time.as_deref().is_none_or(|t| t >= time)
                    || e.last.as_str() > day)
        })
        .min_by(|a, b| {
            a.day
                .as_str()
                .max(day)
                .cmp(b.day.as_str().max(day))
                .then_with(|| a.time.cmp(&b.time))
        })
}
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push(' '),
                Some(c @ ('\\' | ';' | ',')) => out.push(c),
                Some(c) => {
                    out.push('\\');
                    out.push(c);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}
// Gregorian dates as days since the Unix epoch.
fn days(y: i32, m: i32, d: i32) -> i64 {
    let y = y - i32::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    (era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468) as i64
}
fn civil(n: i64) -> (i32, i32, i32) {
    let z = n + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    ((y + i64::from(m <= 2)) as i32, m as i32, d as i32)
}
#[cfg(windows)]
fn local(seconds: i64) -> Option<(i32, i32, i32, i32, i32, i32)> {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SystemTimeToTzSpecificLocalTime(
            zone: *const (),
            utc: *const SystemTime,
            local: *mut SystemTime,
        ) -> i32;
    }
    let (y, m, d) = civil(seconds.div_euclid(86400));
    let t = seconds.rem_euclid(86400);
    let utc = SystemTime {
        year: y as u16,
        month: m as u16,
        weekday: 0,
        day: d as u16,
        hour: (t / 3600) as u16,
        minute: (t % 3600 / 60) as u16,
        second: (t % 60) as u16,
        millis: 0,
    };
    let mut out = SystemTime {
        year: 0,
        month: 0,
        weekday: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
    };
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut out) } == 0 {
        return None;
    }
    Some((
        out.year as i32,
        out.month as i32,
        out.day as i32,
        out.hour as i32,
        out.minute as i32,
        out.second as i32,
    ))
}
#[cfg(unix)]
fn local(seconds: i64) -> Option<(i32, i32, i32, i32, i32, i32)> {
    #[repr(C)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        mday: i32,
        mon: i32,
        year: i32,
        wday: i32,
        yday: i32,
        isdst: i32,
        gmtoff: std::ffi::c_long,
        zone: *const std::ffi::c_char,
    }
    unsafe extern "C" {
        fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let mut out = std::mem::MaybeUninit::<Tm>::uninit();
    if unsafe { localtime_r(&seconds, out.as_mut_ptr()) }.is_null() {
        return None;
    }
    let t = unsafe { out.assume_init() };
    Some((t.year + 1900, t.mon + 1, t.mday, t.hour, t.min, t.sec))
}
#[cfg(not(any(windows, unix)))]
fn local(_: i64) -> Option<(i32, i32, i32, i32, i32, i32)> {
    None
}
fn when(value: &str) -> Option<(i64, bool)> {
    let v = value.trim();
    let b = v.as_bytes();
    if !(b.len() == 8 || b.len() == 15 || (b.len() == 16 && b[15] == b'Z'))
        || (b.len() > 8 && b[8] != b'T')
    {
        return None;
    }
    let number = |a: usize, z: usize| -> Option<i32> {
        let s = v.get(a..z)?;
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    };
    let (mut y, mut m, mut d) = (number(0, 4)?, number(4, 6)?, number(6, 8)?);
    if !(1..=12).contains(&m) || d < 1 || civil(days(y, m, d)) != (y, m, d) {
        return None;
    }
    let timed = b.len() > 8;
    let (mut h, mut min, mut sec) = if timed {
        (number(9, 11)?, number(11, 13)?, number(13, 15)?)
    } else {
        (0, 0, 0)
    };
    if h > 23 || min > 59 || sec > 59 {
        return None;
    }
    if b.last() == Some(&b'Z') {
        (y, m, d, h, min, sec) = local(days(y, m, d) * 86400 + (h * 3600 + min * 60 + sec) as i64)?;
    }
    Some((
        days(y, m, d) * 86400 + (h * 3600 + min * 60 + sec) as i64,
        timed,
    ))
}
fn day(at: i64) -> String {
    let (y, m, d) = civil(at.div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02}")
}
/// Reads an iCalendar file without sending its contents anywhere.
pub fn import_file(path: &Path) -> io::Result<Import> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take((MAX_ICS_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_ICS_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "calendar file is too large",
        ));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "calendar file is not UTF-8"))?;
    Ok(parse_ics(&text))
}
/// TZID wall times are shown as written, as in the original importer; RRULEs are counted, not expanded.
pub fn parse_ics(text: &str) -> Import {
    let mut result = Import::default();
    let mut current: Option<HashMap<String, String>> = None;
    let mut depth = 0;
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with([' ', '\t']) {
            if let Some(last) = lines.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            lines.push(line.into());
        }
    }
    for line in lines {
        if line == "BEGIN:VEVENT" {
            current = Some(HashMap::new());
            depth = 0;
            continue;
        }
        let Some(fields) = current.as_mut() else {
            continue;
        };
        if line.starts_with("BEGIN:") {
            depth += 1;
            continue;
        }
        if line.starts_with("END:") && depth > 0 {
            depth -= 1;
            continue;
        }
        if line == "END:VEVENT" {
            if let Some((start, timed)) = fields.get("DTSTART").and_then(|s| when(s)) {
                if fields.get("STATUS").is_none_or(|s| s != "CANCELLED")
                    && result.events.len() < MAX_EVENTS
                {
                    let end = fields
                        .get("DTEND")
                        .and_then(|s| when(s))
                        .map(|x| x.0)
                        .filter(|end| *end > start)
                        .map(|end| end - 1)
                        .unwrap_or(start);
                    let title = unescape(fields.get("SUMMARY").map_or("", String::as_str));
                    let title = title.trim().chars().take(200).collect::<String>();
                    let t = start.rem_euclid(86400);
                    result.events.push(Event {
                        title: if title.is_empty() {
                            "Untitled event".into()
                        } else {
                            title
                        },
                        location: fields.get("LOCATION").map(|s| unescape(s)),
                        day: day(start),
                        last: day(end),
                        time: timed.then(|| format!("{:02}:{:02}", t / 3600, t % 3600 / 60)),
                    });
                    if fields.get("RRULE").is_some_and(|r| !r.is_empty()) {
                        result.repeating += 1;
                    }
                }
            }
            current = None;
            continue;
        }
        if depth == 0 {
            if let Some((key, value)) = line.split_once(':') {
                let key = key.split(';').next().unwrap_or("");
                fields.insert(key.into(), value.into());
            }
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_and_stores() {
        let text = "BEGIN:VEVENT\r\nSUMMARY:Dentist\\, down\r\n town\r\nDTSTART;TZID=Europe/Istanbul:20261105T143000\r\nDTEND:20261105T150000\r\nLOCATION:Room\\; 2\r\nBEGIN:VALARM\r\nSUMMARY:ring\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20261105\r\nDTEND;VALUE=DATE:20261107\r\nRRULE:FREQ=YEARLY\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSTATUS:CANCELLED\r\nDTSTART:20261105T090000\r\nEND:VEVENT";
        let r = parse_ics(text);
        assert_eq!(r.events.len(), 2);
        assert_eq!(r.repeating, 1);
        assert_eq!(r.events[0].title, "Dentist, downtown");
        assert_eq!(r.events[0].location.as_deref(), Some("Room; 2"));
        assert_eq!(r.events[1].last, "2026-11-06");
        assert_eq!(events_on(&r.events, "2026-11-05")[0].title, "Holiday");
        let dir = crate::test_util::Tmp::new();
        save(dir.path(), &r.events).unwrap();
        save(dir.path(), &r.events).unwrap();
        assert_eq!(load(dir.path()).unwrap(), r.events);
        assert_eq!(
            next_event(&r.events, "2026-11-06", "12:00").unwrap().title,
            "Holiday"
        );
        assert!(when("20260230").is_none());
        assert!(when("20261105T120000Z").is_some());
    }
}
