//! Settings › Advanced › Export / Import settings: the settings file made to travel to another PC (issue 432).
//!
//! Two things a plain copy of `settings.toml` got wrong there:
//! - "rustyfiles in Open / Save dialogs" lives in Windows' registry, not in the file, so an export left it out and the other PC kept
//!   its own (on). The export writes it as `open_save_dialogs`, the import sets it.
//! - Paths of the user's own profile (`C:\Users\me\Downloads`, the pinned folders above all) named a folder only this PC has. The
//!   export writes them as `%USERPROFILE%\Downloads`, and the import puts the profile of the PC it runs on back in.

/// The key the Open / Save dialog choice is written under in an exported file.
pub const DIALOGS_KEY: &str = "open_save_dialogs";
const PROFILE_VAR: &str = "%USERPROFILE%";

/// `value` with a leading `profile` (any letter case, followed by the end or a `\`) written as `%USERPROFILE%`.
fn to_portable(value: &str, profile: &str) -> String {
    let p = profile.trim_end_matches('\\');
    if p.is_empty() || value.len() < p.len() || !value.is_char_boundary(p.len()) {
        return value.to_string();
    }
    let (head, rest) = value.split_at(p.len());
    if head.eq_ignore_ascii_case(p) && (rest.is_empty() || rest.starts_with('\\')) { format!("{PROFILE_VAR}{rest}") } else { value.to_string() }
}

/// `value` with a leading `%USERPROFILE%` (any letter case) replaced by `profile`.
fn from_portable(value: &str, profile: &str) -> String {
    let n = PROFILE_VAR.len();
    if value.len() >= n && value.is_char_boundary(n) && value[..n].eq_ignore_ascii_case(PROFILE_VAR) {
        format!("{}{}", profile.trim_end_matches('\\'), &value[n..])
    } else {
        value.to_string()
    }
}

/// Every string in `v`, at any depth, passed through `f`.
fn map_strings(v: &mut toml::Value, f: &dyn Fn(&str) -> String) {
    match v {
        toml::Value::String(s) => *s = f(s),
        toml::Value::Array(a) => a.iter_mut().for_each(|x| map_strings(x, f)),
        toml::Value::Table(t) => t.iter_mut().for_each(|(_, x)| map_strings(x, f)),
        _ => {}
    }
}

/// The text of an exported settings file: the settings with the profile's paths made portable, and the Open / Save dialog choice.
pub fn export_text(settings: &toml::Table, dialogs_on: bool, profile: &str) -> Result<String, toml::ser::Error> {
    let mut v = toml::Value::Table(settings.clone());
    map_strings(&mut v, &|s| to_portable(s, profile));
    let toml::Value::Table(mut t) = v else { unreachable!() };
    t.insert(DIALOGS_KEY.into(), toml::Value::Boolean(dialogs_on));
    toml::to_string_pretty(&t)
}

/// An exported file read back: the settings text with this PC's profile put in, and the Open / Save dialog choice when the file has
/// one (files exported before 1.0.5 do not).
pub fn import_text(text: &str, profile: &str) -> Result<(String, Option<bool>), toml::de::Error> {
    let mut t: toml::Table = toml::from_str(text)?;
    let dialogs = t.remove(DIALOGS_KEY).and_then(|v| v.as_bool());
    let mut v = toml::Value::Table(t);
    map_strings(&mut v, &|s| from_portable(s, profile));
    Ok((toml::to_string(&v).unwrap_or_default(), dialogs))
}

/// This PC's profile folder (`%USERPROFILE%`), or nothing to replace when it is not set.
pub fn profile() -> String {
    std::env::var("USERPROFILE").unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_paths_travel_as_the_variable_and_come_back_as_this_pcs() {
        let mut t = toml::Table::new();
        t.insert(
            "pinned".into(),
            toml::Value::Array(vec![
                r"C:\Users\Myself\Downloads".into(),
                r"c:\users\myself".into(),
                r"C:\Users\Myselfie\Desktop".into(),
                r"D:\Work".into(),
            ]),
        );
        t.insert("theme".into(), "dark".into());
        let text = export_text(&t, false, r"C:\Users\Myself").unwrap();
        assert!(text.contains(r"%USERPROFILE%\Downloads"), "{text}");
        assert!(text.contains(r"C:\Users\Myselfie\Desktop"), "another user's folder is not the profile");
        assert!(text.contains(r"D:\Work"));
        assert!(text.contains("open_save_dialogs = false"));
        let (back, dialogs) = import_text(&text, r"C:\Users\Other\").unwrap();
        assert_eq!(dialogs, Some(false));
        let t: toml::Table = toml::from_str(&back).unwrap();
        let pinned: Vec<&str> = t["pinned"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(pinned, [r"C:\Users\Other\Downloads", r"C:\Users\Other", r"C:\Users\Myselfie\Desktop", r"D:\Work"]);
        assert!(!t.contains_key(DIALOGS_KEY), "not a setting of the file");
    }

    #[test]
    fn an_older_export_has_no_dialog_choice() {
        let (_, dialogs) = import_text("theme = \"dark\"", r"C:\Users\x").unwrap();
        assert_eq!(dialogs, None);
    }
}
