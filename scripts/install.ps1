# Installs Peeka (and DirectLook, its Quick Look companion) for the current user (no admin rights needed):
#   - from a release zip: uses rustyfiles.exe and directlook.exe next to this script
#   - from the source tree: builds the release binaries first (unless -NoBuild)
#   - copies both to %LOCALAPPDATA%\Programs\rustyfiles
#   - creates a Start Menu shortcut (and a desktop shortcut with -Desktop)
#   - -Default: also makes it the default file manager (folders and Win+E open in rustyfiles;
#     same HKCU keys as Settings > Advanced, undone there or by -Uninstall)
# Uninstall: install.ps1 -Uninstall
param(
    [switch]$NoBuild,
    [switch]$Desktop,
    [switch]$Default,
    [switch]$Uninstall
)
$classes = "HKCU:\Software\Classes"
$winE = "$classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}"
$fmKeys = @("$classes\Folder\shell\open", "$classes\Folder\shell\explore", $winE)
# zip (CompressedFolder) / 7z, rar, tar… (ArchiveFolder) verbs: older versions pointed them here
$archiveKeys = @("$classes\CompressedFolder\shell\open", "$classes\ArchiveFolder\shell\open")
function Set-Verb($key, $command) {
    New-Item -Path $key -Force | Out-Null
    Set-ItemProperty -Path $key -Name "(default)" -Value $command
    Set-ItemProperty -Path $key -Name "DelegateExecute" -Value ""
}
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$dest = Join-Path $env:LOCALAPPDATA "Programs\peeka"
$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Peeka.lnk"
$desktopLnk = Join-Path ([Environment]::GetFolderPath("Desktop")) "Peeka.lnk"

if ($Uninstall) {
    Get-Process Peeka, directlook -ErrorAction SilentlyContinue | Stop-Process
    Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "DirectLook" -ErrorAction SilentlyContinue
    # default file manager: only our own overrides (folders must keep opening after uninstall)
    $open = (Get-ItemProperty "$classes\Folder\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
    if ($open -like "*Peeka*") { $fmKeys | ForEach-Object { Remove-Item $_ -Recurse -Force -ErrorAction SilentlyContinue } }
    foreach ($k in $archiveKeys) {
        if ((Get-ItemProperty "$k\command" -ErrorAction SilentlyContinue).'(default)' -like "*Peeka*") {
            Remove-Item $k -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    # "opens archives" app registration (Default apps / Open with), made by the app itself
    Remove-Item "$classes\peeka.Archive" -Recurse -Force -ErrorAction SilentlyContinue
    foreach ($e in '.zip', '.7z', '.rar', '.tar', '.tgz', '.txz', '.tzst', '.tbz2', '.tbz') {
        Remove-ItemProperty "$classes\$e\OpenWithProgids" -Name "peeka.Archive" -ErrorAction SilentlyContinue
    }
    Remove-Item "HKCU:\Software\peeka" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-ItemProperty "HKCU:\Software\RegisteredApplications" -Name "Peeka" -ErrorAction SilentlyContinue
    # Open/Save dialogs: Windows' own come back (only our registrations go)
    foreach ($c in '{DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7}', '{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}') {
        if ((Get-ItemProperty "$classes\CLSID\$c\InprocServer32" -ErrorAction SilentlyContinue).'(default)' -like "*peeka_dialog.dll") {
            Remove-Item "$classes\CLSID\$c" -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    Remove-Item $startMenu, $desktopLnk -ErrorAction SilentlyContinue
    Remove-Item $dest -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "Peeka was removed. Settings stay in %APPDATA%\isDionn.Peeka; delete that folder to remove them too."
    return
}

# a release zip has the programs next to this script; the source tree builds them
$zip = (Test-Path (Join-Path $PSScriptRoot "peeka.exe")) -and (Test-Path (Join-Path $PSScriptRoot "directlook.exe"))
if ($zip) {
    $exe = Join-Path $PSScriptRoot "peeka.exe"
    $dlExe = Join-Path $PSScriptRoot "directlook.exe"
    $dll = Join-Path $PSScriptRoot "peeka_dialog.dll"
    $guard = Join-Path $PSScriptRoot "peeka-shellguard.exe"
} else {
    if (-not $NoBuild) {
        Push-Location $root
        cargo build --release -p rf-app -p rf-dialog -p rf-shellguard
        if ($LASTEXITCODE -ne 0) { Pop-Location; throw "The build failed." }
        Pop-Location
    }
    $exe = Join-Path $root "target\release\peeka.exe"
    $dlExe = Join-Path $root "target\release\directlook.exe"
    $dll = Join-Path $root "target\release\peeka_dialog.dll"
    # (the Dock hides Windows' taskbar through it, and gives it back if the Dock stops: issue 445)
    $guard = Join-Path $root "target\release\peeka-shellguard.exe"
}
foreach ($e in @($exe, $dlExe, $dll)) { if (-not (Test-Path $e)) { throw "Not found: $e (build with: cargo build --release -p rf-app -p rf-dialog -p rf-shellguard)" } }

New-Item -ItemType Directory $dest -Force | Out-Null
$running = @(Get-Process Peeka, directlook -ErrorAction SilentlyContinue)
$running | Stop-Process -Force -ErrorAction SilentlyContinue
# Stop-Process doesn't wait: the exe stays locked until the process is really gone
$running | Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
for ($try = 1; ; $try++) {
    try { Copy-Item $exe, $dlExe $dest -Force -ErrorAction Stop; break }
    catch {
        if ($try -ge 10) { throw }
        Start-Sleep -Milliseconds 500
    }
}
# the taskbar guard (a release zip of an older version may not have it)
if (Test-Path $guard) {
    try { Copy-Item $guard $dest -Force -ErrorAction Stop }
    catch { Write-Warning "peeka-shellguard.exe was not replaced (in use?): $_" }
} else { Write-Warning "peeka-shellguard.exe not found: without it the Dock cannot hide Windows' taskbar" }
# The dialog DLL may be loaded in running apps (when Open/Save dialogs are on): a loaded DLL
# can't be overwritten but can be renamed. Apps keep the old one; new dialogs load the new.
Get-ChildItem $dest -Filter "peeka_dialog.old-*.dll" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
$dllDest = Join-Path $dest "peeka_dialog.dll"
try { Copy-Item $dll $dllDest -Force -ErrorAction Stop }
catch {
    Rename-Item $dllDest ("peeka_dialog.old-{0}.dll" -f [DateTime]::Now.Ticks) -ErrorAction Stop
    Copy-Item $dll $dllDest -Force -ErrorAction Stop
}

# Windows caches an exe's display name; drop ours so a new FileDescription shows up
$mui = "HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache"
foreach ($n in 'peeka.exe', 'directlook.exe') {
    foreach ($v in 'FriendlyAppName', 'ApplicationCompany') {
        Remove-ItemProperty $mui -Name "$(Join-Path $dest $n).$v" -ErrorAction SilentlyContinue
    }
}

$shell = New-Object -ComObject WScript.Shell
foreach ($lnkPath in @($startMenu) + $(if ($Desktop) { @($desktopLnk) } else { @() })) {
    $lnk = $shell.CreateShortcut($lnkPath)
    $lnk.TargetPath = Join-Path $dest "peeka.exe"
    $lnk.WorkingDirectory = $dest
    $lnk.Description = "Peeka - a fast file manager"
    $lnk.Save()
}
if ($Default) {
    $app = Join-Path $dest "peeka.exe"
    # back up whatever per-user folder verbs exist before overwriting them (once)
    $backup = Join-Path $dest "klasor-acma-yedek.reg"
    $open = (Get-ItemProperty "$classes\Folder\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
    if ((Test-Path "$classes\Folder\shell") -and $open -notlike "*Peeka*" -and -not (Test-Path $backup)) {
        reg.exe export "HKCU\Software\Classes\Folder\shell" $backup /y | Out-Null
        Write-Host "Your previous folder settings were backed up to $backup"
    }
    Set-Verb "$classes\Folder\shell\open\command" "`"$app`" `"%1`""
    Set-Verb "$classes\Folder\shell\explore\command" "`"$app`" `"%1`""
    Set-Verb "$winE\shell\opennewwindow\command" "`"$app`""
    # Windows' own archive handlers stay Explorer's (pointing them here merged "File Explorer"
    # and rustyfiles into one "Open with" entry); archives: Settings → Default apps → rustyfiles
    foreach ($k in $archiveKeys) {
        if ((Get-ItemProperty "$k\command" -ErrorAction SilentlyContinue).'(default)' -like "*Peeka*") {
            Remove-Item $k -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    Write-Host "Folders and Win+E now open in Peeka. To undo: Settings > Advanced, or install.ps1 -Uninstall."
}
# DirectLook was stopped for the copy: start it again (Space on the desktop and in Explorer
# needs it running; otherwise it only comes back at the next sign-in or rustyfiles launch)
$autostart = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).DirectLook
if ($autostart -or ($running | Where-Object { $_.ProcessName -eq "directlook" })) {
    Start-Process -FilePath (Join-Path $dest "directlook.exe") -ArgumentList "--background"
    Write-Host "DirectLook was restarted."
}
Write-Host "Installed to $dest (peeka.exe and directlook.exe)."
Write-Host "Start it from the Start menu: Peeka. Press Space on a file for DirectLook."
