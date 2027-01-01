# The app updates itself (crates/lucent-core/src/updater.rs): this build, installed and running with some settings, finds the
# next version, offers it, and one click installs it. Before that: no network, an offer declined, a download cut short and
# a damaged one, each of which has to leave everything as it was. At the end, the uninstaller's page without and with its box
# ticked. github.com and api.github.com are this PC (test-update-server.py), by its hosts file and a certificate made here:
# the app under test is the one that is published, with nothing in it for the test.
# For a throw-away machine only (CI): it installs and uninstalls for real.
param([string]$SetupDir = "setup", [string]$NextDir = "next")
. "$PSScriptRoot\test-lib.ps1"
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  public struct Rect { public int Left, Top, Right, Bottom; }
  public delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, Each f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  static Win() { SetProcessDPIAware(); }
  static string Class(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  public static string Text(IntPtr h) { var s = new StringBuilder(512); GetWindowText(h, s, 512); return s.ToString(); }
  // The first visible window of this class, and with this text when one is given.
  public static IntPtr Find(string cls, string text) {
    IntPtr hit = IntPtr.Zero;
    EnumWindows((h, l) => { if (IsWindowVisible(h) && Class(h) == cls && (text == "" || Text(h).Contains(text))) { hit = h; return false; } return true; }, IntPtr.Zero);
    return hit;
  }
  public static IntPtr Child(IntPtr parent, string cls, string text) {
    IntPtr hit = IntPtr.Zero;
    EnumChildWindows(parent, (h, l) => { if (IsWindowVisible(h) && Class(h) == cls && Text(h).Replace("&", "").Contains(text)) { hit = h; return false; } return true; }, IntPtr.Zero);
    return hit;
  }
  public static void Click(int x, int y) {
    SetCursorPos(x - 3, y); System.Threading.Thread.Sleep(200); SetCursorPos(x, y); System.Threading.Thread.Sleep(300);
    mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(80); mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    // A card stays as long as the pointer is over it.
    System.Threading.Thread.Sleep(200); SetCursorPos(200, 200);
  }
  public static void ClickAt(IntPtr h, int x, int y) { Rect r; GetWindowRect(h, out r); Click(r.Left + x, r.Top + y); }
  public static void ClickMiddle(IntPtr h) { Rect r; GetWindowRect(h, out r); SetForegroundWindow(h); Click((r.Left + r.Right) / 2, (r.Top + r.Bottom) / 2); }
  public static int Checked(IntPtr h) { return (int)SendMessage(h, 0xF0, IntPtr.Zero, IntPtr.Zero); }
}
"@
$data = "$env:APPDATA\airybar"
$download = "$env:TEMP\airybar-update"
$hosts = "$env:WINDIR\System32\drivers\etc\hosts"
$setup = (Get-ChildItem $SetupDir -Recurse -Filter "Airybar_*_x64-setup.exe" | Select-Object -First 1).FullName
$next = (Get-ChildItem $NextDir -Recurse -Filter "Airybar_*_x64-setup.exe" | Select-Object -First 1).FullName
$version, $nextVersion = @($setup, $next) | ForEach-Object { [regex]::Match($_, 'Airybar_(.+)_x64').Groups[1].Value }
Write-Host "from $version to $nextVersion"

function Kv($key, $value) { python -c "import os,sqlite3,sys;c=sqlite3.connect(os.environ['APPDATA']+'/airybar/lucent.db');c.execute('insert or replace into kv(key,value,updated_at) values(?,?,0)',sys.argv[1:]);c.commit()" $key $value }
function Language($code) { python -c "import json,os,sqlite3,sys;c=sqlite3.connect(os.environ['APPDATA']+'/airybar/lucent.db');s=json.loads(c.execute(\`"select value from kv where key='settings'\`").fetchone()[0]);s['language']=sys.argv[1];c.execute(\`"update kv set value=? where key='settings'\`",(json.dumps(s),));c.commit()" $code }
function Installed { (Get-ItemProperty "HKCU:\$uninstall\Airybar" -ErrorAction SilentlyContinue).DisplayVersion }
function Toast { [Win]::Find("LucentObsidianToast", "") }
function Start-App { Start-Process $new "--hide-taskbar"; Start-Sleep 5 }
function Stop-App { Start-Process $new "--quit" -Wait }
function Log { if (Test-Path "$data\exit.log") { (Get-Content "$data\exit.log") -join "`n" } else { "" } }
function Served { if (Test-Path server.log) { @(Get-Content server.log) } else { @() } }
# The buttons are on their own line under the text, from 62 px on (toast.rs); the window is 23 px bigger than the card.
function Press($which) { [Win]::ClickAt((Toast), $(if ($which -eq "first") { 23 + 82 } else { 23 + 145 }), 23 + 65) }
function Same($when) {
    $now = @(Main-Process "airybar")
    Check "$when the same copy still runs" ($now.Count -eq 1 -and $now[0].ProcessId -eq $script:app)
    Check "$when it is still $version" ((Installed) -eq $version -and (Get-FileHash $new).Hash -eq $script:hash)
    Check "$when the Windows taskbar is still hidden" (-not [Tray]::Visible())
    Check "$when no download is left" (-not (Test-Path "$download\*"))
}

# An installed app with settings of its own.
Start-Process $setup "/S" -Wait
Check "Airybar $version is installed" ((Installed) -eq $version)
$script:hash = (Get-FileHash $new).Hash
Start-Process $new "--hide-taskbar"
Check "it makes its database" (Wait-For 60 { Test-Path "$data\lucent.db" })
Start-Sleep 10
Stop-App
Seed "airybar" "launchAtLogin=True, dockRadius=21, autoHideDock=False"

# GitHub is this PC from here on.
$before = Get-Content $hosts -Raw
$server = $null
try {
    Add-Content $hosts "`r`n127.0.0.1 github.com`r`n127.0.0.1 api.github.com"
    ipconfig /flushdns | Out-Null
    $cert = New-SelfSignedCertificate -DnsName "github.com", "api.github.com" -CertStoreLocation Cert:\LocalMachine\My -KeyExportPolicy Exportable -KeyAlgorithm RSA -KeyLength 2048 -NotAfter (Get-Date).AddDays(2)
    Export-Certificate -Cert $cert -FilePath github.cer | Out-Null
    Import-Certificate github.cer -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
    $secret = ConvertTo-SecureString "test" -AsPlainText -Force
    Export-PfxCertificate -Cert $cert -FilePath github.pfx -Password $secret | Out-Null
    $openssl = @("$env:ProgramFiles\Git\usr\bin\openssl.exe", "$env:ProgramFiles\Git\mingw64\bin\openssl.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
    & $openssl pkcs12 -in github.pfx -out github.pem -nodes -passin pass:test
    Check "the stand-in has its certificate" (Test-Path github.pem)
    Set-Content mode.txt "ok"

    # No network: nobody answers.
    Start-App
    $script:app = @(Main-Process "airybar")[0].ProcessId
    Check "no network: it is written down" (Wait-For 120 { (Log) -match "update check: " })
    Check "no network: nothing is said" ((Toast) -eq [IntPtr]::Zero)
    Same "no network:"
    Stop-App

    $server = Start-Process python "$PSScriptRoot\test-update-server.py", "github.pem", "`"$next`"", $nextVersion -PassThru -NoNewWindow
    Start-Sleep 3

    # An offer, declined.
    Start-App
    $script:app = @(Main-Process "airybar")[0].ProcessId
    Check "the next version is offered" (Wait-For 120 { (Toast) -ne [IntPtr]::Zero })
    Start-Sleep 2
    Save-Screen "1-offer-zh"
    Press "second"
    Check "Later closes the card" (Wait-For 5 { (Toast) -eq [IntPtr]::Zero })
    Start-Sleep 5
    Same "declined:"
    Check "nothing was downloaded" (-not ((Served) -match "download"))
    Stop-App
    Start-App
    $script:app = @(Main-Process "airybar")[0].ProcessId
    Check "the next start asks again" (Wait-For 120 { @((Served) -match "latest").Count -eq 2 })
    Start-Sleep 6
    Check "but does not offer it again so soon" ((Toast) -eq [IntPtr]::Zero)
    Stop-App

    # A download that is cut, then one that is not the file.
    foreach ($mode in "cut", "damaged") {
        Set-Content mode.txt $mode
        Kv "update_offered" "-"
        if ($mode -eq "damaged") { Language "en" }
        Start-App
        $script:app = @(Main-Process "airybar")[0].ProcessId
        Check "${mode}: offered" (Wait-For 120 { (Toast) -ne [IntPtr]::Zero })
        Start-Sleep 2
        if ($mode -eq "damaged") { Save-Screen "1-offer-en" }
        Press "first"
        $why = if ($mode -eq "cut") { "network" } else { "damaged" }
        Check "${mode}: refused" (Wait-For 60 { (Log) -match "update to $nextVersion failed: $why" })
        Start-Sleep 2
        Save-Screen "2-$mode"
        Check "${mode}: it says so" ((Toast) -ne [IntPtr]::Zero)
        Same "${mode}:"
        Stop-App
    }

    # The update.
    Set-Content mode.txt "ok"
    Language "zh"
    Kv "update_offered" "-"
    Start-App
    $script:app = @(Main-Process "airybar")[0].ProcessId
    Check "offered" (Wait-For 120 { (Toast) -ne [IntPtr]::Zero })
    Start-Sleep 2
    Press "first"
    Check "the next version is installed" (Wait-For 90 { (Installed) -eq $nextVersion })
    Check "it was started, as the only copy" (Wait-For 60 { $now = @(Main-Process "airybar"); $now.Count -eq 1 -and $now[0].ProcessId -ne $script:app })
    Check "the program is the new one" ((Get-FileHash $new).Hash -ne $script:hash)
    Check "it says that it was updated" (Wait-For 40 { (Toast) -ne [IntPtr]::Zero })
    Start-Sleep 2
    Save-Screen "3-updated"
    Check "the Windows taskbar is hidden" (-not [Tray]::Visible())
    Check "the download is gone" (Wait-For 90 { -not (Test-Path $download) })
    Check "nothing is left beside the program" (@(Get-ChildItem (Split-Path $new)).Count -eq 2)
    $look = Read-Settings "airybar"
    foreach ($it in '"theme": ?"cobalt"', '"language": ?"zh"', '"dockRadius": ?21', '"hasCompletedSetup": ?true', "Kept pin", "'upgrade_test', 'kept'") { Check "kept: $it" ([bool]($look -match $it)) }
    Check "kept: the pictures" ((Get-Content "$data\widget_media\frame-17.gif") -eq "kept")
    Check "it still starts with the session" ((Get-ItemProperty $run).Airybar -eq "`"$new`"")
    Check "it asks GitHub too" (Wait-For 120 { (Served)[-1] -match "latest" })
    Start-Sleep 5
    Check "and has nothing newer to offer" ((Toast) -eq [IntPtr]::Zero)

    # An installer that cannot write: a folder where the program's new copy has to go.
    New-Item -ItemType Directory "$env:LOCALAPPDATA\Airybar\airybar.new" | Out-Null
    $script:app = @(Main-Process "airybar")[0].ProcessId
    $p = Start-Process $setup "/S /RELAUNCH" -PassThru
    Check "an installer that cannot write ends" ($p.WaitForExit(60000))
    Check "and says so" ($p.ExitCode -ne 0)
    $now = @(Main-Process "airybar")
    Check "the copy that was there never stopped" ($now.Count -eq 1 -and $now[0].ProcessId -eq $script:app -and (Installed) -eq $nextVersion)
    Remove-Item "$env:LOCALAPPDATA\Airybar\airybar.new" -Recurse

    # A program file that stays locked, as by an antivirus: closed for the installer, the app is started again.
    $lock = [IO.File]::Open($new, "Open", "Read", "Read")
    $p = Start-Process $setup "/S /RELAUNCH" -PassThru
    Check "an installer that cannot replace the program ends" ($p.WaitForExit(60000))
    Check "and says so" ($p.ExitCode -ne 0)
    $lock.Close()
    Check "the version that was there runs again" (Wait-For 30 { $now = @(Main-Process "airybar"); $now.Count -eq 1 -and $now[0].ProcessId -ne $script:app })
    Check "nothing is left of the attempt" ((Installed) -eq $nextVersion -and @(Get-ChildItem (Split-Path $new)).Count -eq 2)
} finally {
    Set-Content $hosts $before -NoNewline
    ipconfig /flushdns | Out-Null
    if ($server) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue }
}

# The uninstaller's page. `#32770` is the class of its window; it runs from a copy of itself.
function Uninstall($tick, $name) {
    New-Item -ItemType Directory -Force $download | Out-Null
    Set-Content "$download\Airybar_9.9.9_x64-setup.exe" "x"
    Start-Process "$env:LOCALAPPDATA\Airybar\uninstall.exe"
    Check "${name}: the page opens" (Wait-For 20 { [Win]::Find("#32770", "Airybar") -ne [IntPtr]::Zero })
    Start-Sleep 1
    $page = [Win]::Find("#32770", "Airybar")
    $box = [Win]::Child($page, "Button", "settings")
    Check "${name}: it has the box, not ticked" ($box -ne [IntPtr]::Zero -and [Win]::Checked($box) -eq 0)
    if ($tick) { [Win]::ClickMiddle($box); Start-Sleep 1; Check "${name}: a click ticks it" ([Win]::Checked($box) -eq 1) }
    Save-Screen $name
    [Win]::ClickMiddle([Win]::Child($page, "Button", "Uninstall"))
    Check "${name}: it uninstalls" (Wait-For 60 { -not (Installed) -and -not (Test-Path $new) })
    Check "${name}: it closed the app" (Wait-For 20 { @(Get-Process airybar -ErrorAction SilentlyContinue).Count -eq 0 })
    Check "${name}: the Windows taskbar is back" (Wait-For 10 { [Tray]::Visible() })
    Start-Sleep 2
    $close = [Win]::Child($page, "Button", "Close")
    if ($close -ne [IntPtr]::Zero) { [Win]::ClickMiddle($close) }
    Start-Sleep 2
    Check "${name}: what an update downloaded is gone" (-not (Test-Path $download))
}
$mine = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "Airybar\mine.txt"
New-Item -ItemType Directory -Force (Split-Path $mine) | Out-Null
Set-Content $mine "mine"
Uninstall $false "4-uninstall"
Check "not ticked: the settings stay" ((Read-Settings "airybar") -match "Kept pin")
# Not `-Wait`: that waits for the app it starts too.
$p = Start-Process $setup "/S /RELAUNCH" -PassThru
Check "it installs again" ($p.WaitForExit(60000))
Start-Sleep 15
Check "installed again, the settings are back" ((@(Main-Process "airybar").Count -eq 1) -and [bool]((Read-Settings "airybar") -match '"dockRadius": ?21'))
Uninstall $true "5-uninstall-ticked"
Check "ticked: the settings are gone" (-not (Test-Path $data))
Check "ticked: the files in Documents stay" ((Get-Content $mine) -eq "mine")

Copy-Item server.log upgrade-log\ -ErrorAction SilentlyContinue
if ($script:failed) { throw "$($script:failed) check(s) failed" }
