# What test-upgrade.ps1 and test-update.ps1 share. For a throw-away machine only (CI): they install and uninstall for real.
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "throw-away machines only" }
New-Item -ItemType Directory -Force upgrade-log | Out-Null
$script:failed = 0
function Check($what, $ok) { Write-Host ("{0}  {1}" -f $(if ($ok) { "ok  " } else { "FAIL" }), $what); if (-not $ok) { $script:failed++ } }
function Save-Screen($name) {
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $b = [Windows.Forms.SystemInformation]::VirtualScreen
        $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
        [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
        $bmp.Save("$pwd\upgrade-log\$name.png")
    } catch { Write-Host "no screenshot: $_" }
}
# The app itself, without its helper processes (guardian, key helper).
function Main-Process($name) { @(Get-CimInstance Win32_Process -Filter "Name='$name.exe'" | Where-Object { $_.CommandLine -notmatch "--lucent-" }) }
function Read-Settings($folder) { python -c "import os,sqlite3;c=sqlite3.connect(os.environ['APPDATA']+'/$folder/lucent.db');print('\n'.join(str(r) for r in c.execute('select * from kv')))" }
function Wait-For($seconds, $test) { for ($i = 0; $i -lt $seconds; $i++) { if (& $test) { return $true }; Start-Sleep 1 }; return $false }
# A finished setup, a look, a pin and a picture of its own, as a real user has.
function Seed($folder, $more) {
    @"
import json, os, sqlite3
c = sqlite3.connect(os.environ['APPDATA'] + '/$folder/lucent.db')
row = c.execute("select value from kv where key='settings'").fetchone()
s = json.loads(row[0]) if row else {'schema': 8}
s.update(hasCompletedSetup=True, theme='cobalt', language='zh', $more)
pad = r'C:\Windows\notepad.exe'
pins = [dict(target=pad, name='Kept pin', iconKey=pad, exe=pad)]
for key, value in (('settings', json.dumps(s)), ('pinned_apps', json.dumps(pins)), ('upgrade_test', 'kept')):
    c.execute("insert or replace into kv(key, value, updated_at) values(?, ?, 0)", (key, value))
c.commit()
"@ | Set-Content seed.py -Encoding ascii
    python seed.py
    Check "settings were seeded" ($LASTEXITCODE -eq 0)
    New-Item -ItemType Directory -Force "$env:APPDATA\$folder\widget_media" | Out-Null
    Set-Content "$env:APPDATA\$folder\widget_media\frame-17.gif" "kept"
}
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Tray {
  [StructLayout(LayoutKind.Sequential)] struct AppBar { public int size; public IntPtr window; public uint message, edge; public int left, top, right, bottom; public IntPtr param; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint m, ref AppBar d);
  public static bool Visible() { return IsWindowVisible(FindWindow("Shell_TrayWnd", null)); }
  public static bool AutoHides() { var d = new AppBar(); d.size = Marshal.SizeOf(typeof(AppBar)); return (SHAppBarMessage(4, ref d).ToInt64() & 1) == 1; }
}
"@

$uninstall = "Software\Microsoft\Windows\CurrentVersion\Uninstall"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$new = "$env:LOCALAPPDATA\Airybar\airybar.exe"
