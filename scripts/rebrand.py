#!/usr/bin/env python3
"""Turns a rustyfiles tree into Peeka: names, identifiers, file names, translation ids.
Run from the repository root. Safe to run twice. Used once by hand and nightly by .github/workflows/upstream-sync.yml."""
import json
import pathlib
import re
import subprocess

SKIP = {"LICENSE", "scripts/rebrand.py", ".github/workflows/upstream-sync.yml"}
SLASH_COMMENT = {".rs", ".swift", ".rc"}
HASH_COMMENT = {".yml", ".yaml", ".ps1", ".py", ".sh", ".toml"}
DATA = "isDionn.Peeka"  # data folders, install folder, update pack id: %LOCALAPPDATA%\Peeka is the old Peeka's

SUFFIX = {"ı": "yı", "ın": "nın", "ınki": "nınki", "ınkini": "nınkini", "ınkidir": "nınkidir", "a": "ya", "ta": "da", "tan": "dan"}

RULES = [
    (r"github\.com/gelenmedya/rustyfiles", "github.com/isDionn/peeka"),
    (r"repos/gelenmedya/rustyfiles", "repos/isDionn/peeka"),
    (r"raw\.githubusercontent\.com/gelenmedya/rustyfiles", "raw.githubusercontent.com/isDionn/peeka"),
    (r"gelenmedya/rustyfiles", "isDionn/peeka"),
    (r"com\.rustyfiles\.mac", "com.isdionn.peeka"),
    # lower-case identifiers that stand alone in quotes
    (r'((?:contains|names_for|names_in_session)\(|scheme (?:==|=) |_ => |ProcessName = )"rustyfiles"', r'\1"peeka"'),
    (r'(?m)^name = "rustyfiles"$', 'name = "peeka"'),
    (r'("InternalName", |\("rustyfiles\.rc", )"rustyfiles"', r'\1"peeka"'),
    (r'\("rustyfiles", "rustyfiles"\)', '("peeka", "Peeka")'),
    (r'appendingPathComponent\("rustyfiles"', 'appendingPathComponent("%s"' % DATA),
    (r'(start_with_windows_as\()"DirectLook"', r'\1"Peeka DirectLook"'),
    # installer: pack id and author (--packTitle stays the product name)
    (r"(vpk pack -u )rustyfiles\b", r"\g<1>" + DATA),
    (r'--packAuthors "Özer Güzel"', '--packAuthors "isDionn"'),
    (r'("CompanyName", )"Gelen Medya"', r'\1"isDionn"'),
    (r"velopack\.rustyfiles", "velopack." + DATA),
    # upstream writes one test event's name with a single backslash (a carriage return); "\p" would not compile
    (r'(?<!r)"Local\\rustyfiles', r'"Local\\\\peeka'),
    # data and install folders
    (r'join\("rustyfiles"\)', 'join("%s")' % DATA),
    (r"((?:%LOCALAPPDATA%|%LocalAppData%|%APPDATA%|AppData(?:\\{1,2}|/)(?:Local|Roaming)|Application Support|Support|Library/Logs)(?:\\{1,2}|/))rustyfiles(?![-\w])",
     lambda m: m[1] + DATA),
    # Turkish suffixes follow the vowel, English possessive
    (r"rustyfiles(['’])(ınkidir|ınkini|ınki|ın|ı|tan|ta|a)(?!\w)", lambda m: "Peeka" + m[1] + SUFFIX[m[2]]),
    (r"(?<!['\"\w])rustyfiles(['’])(?=lar)", lambda m: "Peeka" + m[1]),
    (r"(?<!['\"\w\\/.-])rustyfiles['’](?![\w'\"])", "Peeka's"),
    (r"rustyfiles\.lnk", "Peeka.lnk"),
    (r"((?i:appdata)\\local\\)RUSTYFILES", r"\g<1>ISDIONN.PEEKA"),
    (r"rustyfiles' (?=[a-z])", "Peeka's "),
    (r"RUSTYFILES", "PEEKA"),
    (r"Rusty[ -]?[Ff]iles", "Peeka"),
    # identifiers (file names, pipes, paths, schemes) are lower case; the word on its own is the product name
    (r"(?<=[._/\\-])rustyfiles|rustyfiles(?=[_/-]|\.\w|:[^\s\"]|\\[^nrt\"'])", "peeka"),
    (r"rustyfiles", "Peeka"),
    (r"_Peeka\._udp", "_peeka._udp"),
]
# names that do not carry "rustyfiles" and would still meet an installed rustyfiles
EXTRA = {
    # the HyperDownload add-on (a separate program of upstream's) reads this key by name
    "crates/rf-app/src/hyperdownload.rs": [('"Peeka": me', '"rustyfiles": me')],
    "crates/rf-app/src/look/ipc.rs": [('pub const APP: &str = "directlook";', 'pub const APP: &str = "peeka-directlook";')],
}


def fnv(key):
    h = 0x811C9DC5
    for b in key.encode("utf-8"):
        h = ((h ^ b) * 0x01000193) & 0xFFFFFFFF
    return "%08x" % h


def sub(text):
    for pat, new in RULES:
        text = re.sub(pat, new, text)
    return text


def convert(path, text):
    ext = pathlib.PurePosixPath(path).suffix
    mark = "//" if ext in SLASH_COMMENT else "#" if ext in HASH_COMMENT else None
    out = []
    for line in text.split("\n"):
        keep = mark and line.lstrip().startswith(mark) and not line.lstrip().startswith("#requires")
        out.append(line if keep else sub(line))
    text = "\n".join(out)
    for old, new in EXTRA.get(path, []):
        text = text.replace(old, new)
    return text


def remap_locales(root):
    loc = root / "crates/rf-app/locales"
    src_path = loc / "_source.json"
    if not src_path.exists():
        return
    source = json.loads(src_path.read_text(encoding="utf-8"))
    ids = {e["id"]: fnv(e["key"]) for e in source if e["id"] != fnv(e["key"])}
    if not ids:
        return
    for f in sorted(loc.glob("*.json")):
        text = f.read_bytes().decode("utf-8")
        text = re.sub(r'"([0-9a-f]{8})"', lambda m: '"%s"' % ids.get(m[1], m[1]), text)
        f.write_bytes(text.encode("utf-8"))


def removed(path):
    return (path in {".github/FUNDING.yml", ".github/ISSUE_TEMPLATE/config.yml",
                     ".github/workflows/badges.yml", ".github/workflows/virustotal.yml",
                     ".github/workflows/sign-test.yml",
                     "crates/rf-app/src/donate.rs"}
            or path.startswith((".signpath/", "docs/forum/", "docs/readme/", "packaging/winget/"))
            or bool(re.fullmatch(r"README\.[^.]+(?:-[^.]+)?\.md", path)))


def main():
    root = pathlib.Path.cwd()
    files = sorted(subprocess.check_output(["git", "ls-files", "-z"]).decode("utf-8").split("\0"))
    for path in filter(None, files):
        f = root / path
        if path in SKIP or not f.is_file():
            continue
        if removed(path):
            f.unlink()
            continue
        raw = f.read_bytes()
        if b"\0" in raw:
            continue
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            continue
        new = convert(path, text)
        if new != text:
            f.write_bytes(new.encode("utf-8"))
    remap_locales(root)
    # file and folder names
    for path in filter(None, files):
        new = re.sub(r"RustyFiles", "Peeka", path).replace("rustyfiles", "peeka")
        if new != path and (root / path).is_file() and not path.startswith("packaging/"):
            (root / new).parent.mkdir(parents=True, exist_ok=True)
            if (root / new).exists():
                raise RuntimeError(f"Rebrand destination already exists: {new}")
            subprocess.check_call(["git", "mv", path, new])


def selfcheck():
    assert sub('description = "rustyfiles\' own"') == 'description = "Peeka\'s own"'
    assert sub(r"c:\appdata\local\RUSTYFILES\x") == r"c:\appdata\local\ISDIONN.PEEKA\x"
    assert sub("rustyfiles'ı aç") == "Peeka'yı aç"
    assert sub("in rustyfiles' list") == "in Peeka's list"
    assert sub('"rustyfiles.exe" rustyfiles.') == '"peeka.exe" Peeka.'
    assert sub(r"%APPDATA%\rustyfiles\x") == r"%APPDATA%\isDionn.Peeka\x"
    assert sub('x.contains("rustyfiles")') == 'x.contains("peeka")'
    assert sub('join("rustyfiles")') == 'join("isDionn.Peeka")'
    assert sub("_rustyfiles._udp.local.") == "_peeka._udp.local."
    assert sub("RUSTYFILES_MUTE rustyfiles_dialog rustyfiles:home") == "PEEKA_MUTE peeka_dialog peeka:home"


if __name__ == "__main__":
    selfcheck()
    main()
