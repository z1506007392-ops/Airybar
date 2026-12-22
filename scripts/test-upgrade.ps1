# Installs a real former version (-From obsidian: the original author's Lucent Obsidian 3.0.25, which this app comes from; nsis | msi: Lucent 2.1.6;
# none), gives it some settings, then runs the Airybar installer over it while it runs, and checks what is left. For a
# throw-away machine only (CI): it installs and uninstalls for real.
param([ValidateSet("obsidian", "nsis", "msi", "none")][string]$From = "obsidian", [string]$SetupDir = "setup")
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
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Tray {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  public static bool Visible() { return IsWindowVisible(FindWindow("Shell_TrayWnd", null)); }
}
"@

$uninstall = "Software\Microsoft\Windows\CurrentVersion\Uninstall"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$old = "$env:LOCALAPPDATA\Lucent\lucent.exe"
$release = "https://github.com/Ayoub-Yone/Lucent/releases/download/v2.1.6"
$approved = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
$desk = [Environment]::GetFolderPath("Desktop")
if ($From -eq "obsidian") {
    $old = "$env:LOCALAPPDATA\Lucent Obsidian\lucent-obsidian.exe"
    # This repository no longer publishes its versions from before the new name. The author's has the same names and folders.
    Invoke-WebRequest "https://github.com/Ayoub-Yone/Lucent-Obsidian/releases/download/v3.0.25/LucentObsidian_3.0.25_x64-setup.exe" -OutFile old.exe -UseBasicParsing
    if ((Get-FileHash .\old.exe -Algorithm SHA256).Hash -ne "55614aeca691be931a90c53918bc2ae82740cbf79811d39699dcbd6476a08c91") { throw "not the Lucent Obsidian 3.0.25 this test was written for" }
    Start-Process .\old.exe "/S" -Wait
    Check "Lucent Obsidian 3.0.25 is installed" (Test-Path $old)
    Start-Process $old "--hide-taskbar"
    Check "it makes its database" (Wait-For 60 { Test-Path "$env:APPDATA\lucent-obsidian\lucent.db" })
    Start-Sleep 10
    Start-Process $old "--quit" -Wait
    @"
import json, os, sqlite3
c = sqlite3.connect(os.environ['APPDATA'] + '/lucent-obsidian/lucent.db')
row = c.execute("select value from kv where key='settings'").fetchone()
s = json.loads(row[0]) if row else {}
s.update(hasCompletedSetup=True, theme='cobalt', language='zh', launchAtLogin=True, dockRadius=21)
c.execute("insert or replace into kv(key, value, updated_at) values('settings', ?, 0)", (json.dumps(s),))
c.execute("insert or replace into kv(key, value, updated_at) values('upgrade_test', 'kept', 0)")
c.commit()
"@ | Set-Content seed.py -Encoding ascii
    python seed.py
    Check "settings were seeded" ($LASTEXITCODE -eq 0)
    New-Item -ItemType Directory -Force "$env:APPDATA\lucent-obsidian\widget_media" | Out-Null
    Set-Content "$env:APPDATA\lucent-obsidian\widget_media\marker.txt" "kept"
    # Turned off in Task Manager: must stay off under the new name.
    if (-not (Test-Path $approved)) { New-Item $approved -Force | Out-Null }
    New-ItemProperty $approved -Name LucentObsidian -PropertyType Binary -Value ([byte[]](3,0,0,0,1,2,3,4,5,6,7,8)) -Force | Out-Null
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut("$desk\Lucent Obsidian.lnk")
    $link.TargetPath = $old; $link.Save()
    Start-Process $old "--hide-taskbar"
    Start-Sleep 20
    Save-Screen "1-lucent-obsidian"
    Check "Lucent Obsidian runs, the Windows taskbar hidden" ((@(Main-Process "lucent-obsidian").Count -eq 1) -and -not [Tray]::Visible())
    Check "it starts with the session" ((Get-Item $run).Property -contains "LucentObsidian")
} elseif ($From -eq "nsis") {
    Invoke-WebRequest "$release/Lucent_2.1.6_x64-setup.exe" -OutFile old.exe -UseBasicParsing
    Start-Process .\old.exe "/S" -Wait
} elseif ($From -eq "msi") {
    Invoke-WebRequest "$release/Lucent_2.1.6_x64_en-US.msi" -OutFile old.msi -UseBasicParsing
    Start-Process msiexec "/i old.msi /qn /norestart" -Wait
    $old = "$env:ProgramFiles\Lucent\lucent.exe"
}
if ($From -in "nsis", "msi") {
    Check "Lucent 2.1.6 is installed" (Test-Path $old)
    Start-Process $old
    Check "Lucent 2.1.6 makes its database" (Wait-For 60 { Test-Path "$env:APPDATA\lucent\lucent.db" })
    Start-Sleep 25
    # A finished setup and a look of its own, as a real user has.
    # Forced: on a first start its setup window is open and ignores a polite request.
    cmd /c "taskkill /F /IM lucent.exe >nul 2>&1"
    Check "Lucent 2.1.6 closes" (Wait-For 20 { @(Get-Process lucent -ErrorAction SilentlyContinue).Count -eq 0 })
    @"
import json, os, sqlite3
c = sqlite3.connect(os.environ['APPDATA'] + '/lucent/lucent.db')
row = c.execute("select value from kv where key='settings'").fetchone()
s = json.loads(row[0]) if row else {'schema': 8}
s.update(hasCompletedSetup=True, theme='cobalt', language='en', autoHideDock=False, trayPinned=['explorer'], disabledModules=[])
c.execute("insert or replace into kv(key, value, updated_at) values('settings', ?, 0)", (json.dumps(s),))
c.commit()
"@ | Set-Content seed.py -Encoding ascii
    python seed.py
    Check "settings were seeded" ($LASTEXITCODE -eq 0)
    Start-Process $old
    Start-Sleep 20
    Save-Screen "1-lucent"
    Get-Process lucent -ErrorAction SilentlyContinue | Format-Table Id, Path | Out-String | Write-Host
    Set-Content "$env:APPDATA\lucent\marker.txt" "kept"
    if ($From -eq "nsis") {
        $link = (New-Object -ComObject WScript.Shell).CreateShortcut("$([Environment]::GetFolderPath('Desktop'))\Lucent.lnk")
        $link.TargetPath = $old; $link.Save()
    }
}

$setup = (Get-ChildItem $SetupDir -Recurse -Filter "Airybar_*_x64-setup.exe" | Select-Object -First 1).FullName
$arguments = if ($From -in "none", "obsidian") { "/S /RELAUNCH" } else { "/P /R /UPDATE /ARGS" }
$p = Start-Process $setup $arguments -PassThru
Check "the installer ends" ($p.WaitForExit(180000))
Start-Sleep 25
Save-Screen "2-airybar"

$new = "$env:LOCALAPPDATA\Airybar\airybar.exe"
Check "Airybar is installed" (Test-Path $new)
Check "one copy of Airybar runs" (@(Main-Process "airybar").Count -eq 1)
Check "no former version left running" (@(Get-Process lucent, lucent-obsidian -ErrorAction SilentlyContinue).Count -eq 0)
Check "the Windows taskbar is hidden" (-not [Tray]::Visible())
Check "its Start menu shortcut exists" (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Airybar.lnk")
Check "it is in Windows' installed apps" (Test-Path "HKCU:\$uninstall\Airybar")
Check "its data folder exists" (Test-Path "$env:APPDATA\airybar\lucent.db")
$names = if (Test-Path $run) { (Get-Item $run).Property } else { @() }
Write-Host "Run: $($names -join ', ')"
Check "it starts with the session" ((Get-ItemProperty $run).Airybar -eq "`"$new`"")
Check "no former version does" (-not ($names -like "Lucent*"))
if ($From -eq "obsidian") {
    Check "the old program is gone" (-not (Test-Path "$env:LOCALAPPDATA\Lucent Obsidian"))
    Check "the old entry is gone" (-not (Test-Path "HKCU:\$uninstall\LucentObsidian"))
    Check "the old Start menu shortcut is gone" (-not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lucent Obsidian.lnk"))
    Check "the desktop shortcut moved" ((Test-Path "$desk\Airybar.lnk") -and -not (Test-Path "$desk\Lucent Obsidian.lnk"))
    Check "the old data stays" (Test-Path "$env:APPDATA\lucent-obsidian\lucent.db")
    $look = Read-Settings "airybar"
    foreach ($kept in '"theme": ?"cobalt"', '"language": ?"zh"', '"hasCompletedSetup": ?true', '"dockRadius": ?21', "'upgrade_test', 'kept'") { Check "carried over: $kept" ([bool]($look -match $kept)) }
    Check "the pictures were copied" ((Get-Content "$env:APPDATA\airybar\widget_media\marker.txt" -ErrorAction SilentlyContinue) -eq "kept")
    $choice = Get-ItemProperty $approved
    Check "Task Manager's choice carried over" (($choice.Airybar[0] -eq 3) -and ($null -eq $choice.LucentObsidian))

    # The next update: the same installer over the running copy.
    $p = Start-Process $setup "/S /RELAUNCH" -PassThru
    Check "a second install ends" ($p.WaitForExit(180000))
    Start-Sleep 20
    Check "still one copy" (@(Main-Process "airybar").Count -eq 1)
    Check "the settings are still there" ([bool]((Read-Settings "airybar") -match '"dockRadius": ?21'))
    Check "the Windows taskbar is hidden again" (-not [Tray]::Visible())

    # Ended by force: the guardian gives the Windows taskbar back.
    Stop-Process -Id @(Main-Process "airybar")[0].ProcessId -Force
    Check "the Windows taskbar comes back after a crash" (Wait-For 15 { [Tray]::Visible() })
    Start-Process $new "--hide-taskbar"
    Start-Sleep 15
    Check "it starts again" ((@(Main-Process "airybar").Count -eq 1) -and -not [Tray]::Visible())
}
if ($From -in "nsis", "msi") {
    Check "the old exe is gone" (-not (Test-Path $old))
    Check "the old entry is gone" (-not (Test-Path "HKCU:\$uninstall\Lucent"))
    Check "the old data stays" (Test-Path "$env:APPDATA\lucent\lucent.db")
    $look = Read-Settings "airybar"
    Check "the theme and the finished setup carried over" (($look -match '"theme": ?"cobalt"') -and ($look -match '"hasCompletedSetup": ?true'))
    Check "the data was copied" ((Get-Content "$env:APPDATA\airybar\marker.txt" -ErrorAction SilentlyContinue) -eq "kept")
}
if ($From -eq "nsis") {
    Check "the desktop shortcut moved" ((Test-Path "$desk\Airybar.lnk") -and -not (Test-Path "$desk\Lucent.lnk"))
}

Start-Process "$env:LOCALAPPDATA\Airybar\uninstall.exe" "/S" -Wait
Check "uninstalling closes it" (Wait-For 40 { @(Get-Process airybar -ErrorAction SilentlyContinue).Count -eq 0 })
Check "the Windows taskbar is back" (Wait-For 10 { [Tray]::Visible() })
Check "nothing starts with the session any more" (-not ((Get-Item $run).Property -like "Airybar"))
Save-Screen "3-uninstalled"
Copy-Item "$env:APPDATA\lucent\exit.log" upgrade-log\ -ErrorAction SilentlyContinue
if (Test-Path upgrade-log\exit.log) { Get-Content upgrade-log\exit.log }
if ($script:failed) { throw "$($script:failed) check(s) failed" }
