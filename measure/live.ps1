. ./scripts/test-lib.ps1
function Log { if (Test-Path "$env:APPDATA\airybar\exit.log") { (Get-Content "$env:APPDATA\airybar\exit.log") -join "`n" } else { "" } }
$t = Get-Content ./scripts/test-update.ps1 -Raw
Invoke-Expression ([regex]::Match($t, '(?s)Add-Type @"\r?\nusing System; using System.Runtime.InteropServices; using System.Text;.*?\r?\n"@').Value)
$setup = (Get-ChildItem C:/BuildCache/lucent-optimized/dist/bundle/nsis -Filter "*.exe")[0].FullName
Write-Host $setup
Start-Process $setup "/S" -Wait
Start-Process $new "--hide-taskbar"
Wait-For 60 { Test-Path "$env:APPDATA\airybar\lucent.db" } | Out-Null
Start-Sleep 10
Start-Process $new "--quit" -Wait
Seed "airybar" "launchAtLogin=True, dockRadius=21, autoHideDock=False"
Start-Process $new "--hide-taskbar"
Check "the real 1.0.4 is offered" (Wait-For 120 { [Win]::Find("LucentObsidianToast", "") -ne [IntPtr]::Zero })
Start-Sleep 2
Save-Screen "live-1-offer"
[Win]::ClickAt([Win]::Find("LucentObsidianToast", ""), 105, 88)
Start-Sleep 1
Save-Screen "live-2-clicked"
Check "1.0.4 is installed" (Wait-For 120 { (Get-ItemProperty "HKCU:\$uninstall\Airybar").DisplayVersion -eq "1.0.4" })
Start-Sleep 20
Check "it runs" (@(Main-Process "airybar").Count -eq 1)
Check "settings kept" ([bool]((Read-Settings "airybar") -match '"dockRadius": ?21'))
Save-Screen "live-3-after"
Log
if ($script:failed) { throw "failed" }
