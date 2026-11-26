//! The plugin catalogue (`sdk/catalog.json` in Peeka's repository): a list the owner can browse in Settings. It is
//! remote input, so each entry passes the same checks as a plugin's `hello`. Peeka never downloads or runs a plugin:
//! "Get" opens its page, and a plugin the owner then starts asks for its permissions in the usual approval window.

use serde::Serialize;
use serde_json::Value;

use super::{manifest, Scope};

/// Asked only when the owner clicks "Browse plugins" (`notch_win::update::get`).
pub const HOST: &str = "raw.githubusercontent.com";
pub const PATH: &str = "/isDionn/peeka/main/sdk/catalog.json";
/// "Get" hands the address to Windows, so only Peeka's own repository is accepted.
const PAGE: &str = "https://github.com/isDionn/peeka/";
const MAX_ENTRIES: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub description: String,
    pub scopes: Vec<Scope>,
    /// Stays in Rust.
    #[serde(skip)]
    pub url: String,
}

fn entry(v: &Value) -> Option<Entry> {
    let m = manifest::parse(v).ok()?;
    let description = crate::alerts::text(v.get("description")?, 200)?;
    let url = v.get("url")?.as_str()?;
    let safe = url.starts_with(PAGE) && !url.contains("..") && url.chars().all(|c| c.is_ascii_graphic() && c != '"');
    safe.then(|| Entry { id: m.id, name: m.name, publisher: m.publisher, description, scopes: m.scopes, url: url.into() })
}

/// None = not a catalogue at all; a bad entry is only left out.
pub fn parse(body: &str) -> Option<Vec<Entry>> {
    let v: Value = serde_json::from_str(body).ok()?;
    Some(v.get("plugins")?.as_array()?.iter().filter_map(entry).take(MAX_ENTRIES).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_shipped_catalogue_parses_whole() {
        let body = include_str!("../../../../sdk/catalog.json");
        let all: Value = serde_json::from_str(body).unwrap();
        assert_eq!(parse(body).unwrap().len(), all["plugins"].as_array().unwrap().len());
    }

    #[test]
    fn bad_entries_are_left_out_and_the_address_stays_in_rust() {
        let good = json!({"id":"com.example.a","name":"A","publisher":"P","version":"1","api":1,
            "scopes":["card.module"],"description":"d","url":"https://github.com/isDionn/peeka/tree/main/sdk"});
        let with = |k: &str, v: Value| {
            let mut e = good.clone();
            e[k] = v;
            e
        };
        let body = json!({"plugins":[good,
            with("url", json!("http://github.com/isDionn/peeka/x")),
            with("url", json!("https://evil.test/https://github.com/isDionn/peeka/")),
            with("url", json!("https://github.com/isDionn/peeka/../../other/repo")),
            with("url", json!("file:///C:/a.exe")),
            with("scopes", json!(["keyboard.read"])),
            with("description", json!(""))]});
        let list = parse(&body.to_string()).unwrap();
        assert_eq!(list.len(), 1);
        assert!(serde_json::to_value(&list[0]).unwrap().get("url").is_none());
        assert!(parse("<html>").is_none() && parse("{}").is_none());
    }
}
