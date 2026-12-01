//! The "Commands" card's list: `commands.txt` in the data folder, written by the owner in an editor, one `Name = command`
//! a line. The page only ever sends a row number and that row's name, never a command line.

pub const FILE: &str = "commands.txt";
pub const MAX: usize = 12;

pub const TEMPLATE: &str = "# Peeka commands: one per line, as  Name = command\r\n# They run in a hidden Command Prompt in your user folder, and stop after 30 seconds.\r\nMy IP address = ipconfig | findstr IPv4\r\n";

/// (name, command line); blank lines, `#` comments and lines without both halves are skipped.
pub fn parse(text: &str) -> Vec<(String, String)> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(name, line)| {
            (
                name.trim().chars().take(40).collect::<String>(),
                line.trim().to_string(),
            )
        })
        .filter(|(name, line)| !name.is_empty() && !line.is_empty())
        .take(MAX)
        .collect()
}

#[test]
fn parses_named_lines_only() {
    let list = parse(
        "\u{feff}# c = d\r\n\r\nPing = ping -n 1 127.0.0.1\r\nbroken\r\n = x\r\nSet = set A=1\r\n",
    );
    assert_eq!(
        list,
        [
            ("Ping".into(), "ping -n 1 127.0.0.1".into()),
            ("Set".into(), "set A=1".into())
        ]
    );
    assert_eq!(parse(TEMPLATE).len(), 1);
}
