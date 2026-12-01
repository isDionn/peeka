//! Quick notes and to-dos stored on this PC.
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

pub const MAX: usize = 50;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickNote {
    pub id: u64,
    pub text: String,
    pub done: bool,
}
pub fn path(dir: &Path) -> PathBuf {
    dir.join("quick-notes.json")
}
pub fn load(dir: &Path) -> io::Result<Vec<QuickNote>> {
    crate::storage::load(&path(dir))
}
pub fn save(dir: &Path, notes: &[QuickNote]) -> io::Result<()> {
    if notes.len() > MAX {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "too many notes",
        ));
    }
    crate::storage::save(&path(dir), &notes)
}
pub fn add(notes: &mut Vec<QuickNote>, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 280 || notes.len() >= MAX {
        return false;
    }
    let Some(id) = notes.iter().map(|n| n.id).max().unwrap_or(0).checked_add(1) else {
        return false;
    };
    notes.insert(
        0,
        QuickNote {
            id,
            text: text.into(),
            done: false,
        },
    );
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let dir = crate::test_util::Tmp::new();
        let mut notes = load(dir.path()).unwrap();
        assert!(add(&mut notes, "  task  "));
        notes[0].done = true;
        save(dir.path(), &notes).unwrap();
        save(dir.path(), &notes).unwrap();
        assert_eq!(load(dir.path()).unwrap(), notes);
    }
}
