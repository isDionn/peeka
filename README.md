# Peeka

A file manager and desktop shell for Windows (and macOS, beta), written in Rust.

- Tabs, dual panes, archives that open like folders, bulk rename, undo, instant name search.
- DirectLook: press Space on a file to preview it, with its own video and audio player.
- Ferry: send files to your other computers on the same network.
- Experimental, off by default: HyperGlass, the Dock (in place of the taskbar), a desktop of its own, a window switcher.

## Download

[Releases](https://github.com/isDionn/peeka/releases). Windows 11, x64 and ARM64. Linux is not supported.

## Build from source

You need [Rust](https://rustup.rs) 1.95 or newer and the Visual Studio Build Tools with the
"Desktop development with C++" workload.

```powershell
git clone https://github.com/isDionn/peeka
cd peeka
.\scripts\install.ps1            # builds, then installs for your user
.\scripts\install.ps1 -Uninstall
```

Settings are stored in `%APPDATA%\isDionn.Peeka\settings.toml`.

If Open/Save dialogs in other apps fail after Peeka's files were removed without an uninstall, start Peeka again, or run:

```powershell
Remove-Item -Recurse "HKCU:\Software\Classes\CLSID\{DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7}", "HKCU:\Software\Classes\CLSID\{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}"
```

## Privacy and license

No telemetry; see the [privacy policy](PRIVACY.md). Questions and bugs: [issues](https://github.com/isDionn/peeka/issues).
MIT, see [LICENSE](LICENSE).
