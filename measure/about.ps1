. ./scripts/test-lib.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Settings { [Windows.Automation.AutomationElement]::RootElement.FindAll("Children", [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -like "Lucent*" -and $_.Current.BoundingRectangle.Width -gt 500 -and $_.Current.BoundingRectangle.Height -gt 400 } | Select-Object -First 1 }
function Names { (Settings).FindAll("Descendants", [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } }
$setup = (Get-ChildItem setup -Recurse -Filter "*.exe")[0].FullName
Start-Process $setup "/S" -Wait
Start-Process $new "--hide-taskbar"
Wait-For 60 { Test-Path "$env:APPDATA\airybar\lucent.db" } | Out-Null
Start-Sleep 10
foreach ($l in "zh", "en") {
    Start-Process $new "--quit" -Wait
    Seed "airybar" "autoHideDock=False"
    Start-Process $new "--open-settings about --lang $l"
    Start-Sleep 8
    Save-Screen "about-$l-1"
    $w = Settings
    if (-not $w) { [Windows.Automation.AutomationElement]::RootElement.FindAll("Children", [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "$($_.Current.ClassName) | $($_.Current.Name) | $($_.Current.BoundingRectangle)" } }
    Names | Out-Null; Start-Sleep 2; (Names) -join " / "
    $name = if ($l -eq "en") { "Check now" } else { -join [char[]](0x68C0, 0x67E5, 0x66F4, 0x65B0) }
    $b = (Settings).FindFirst("Descendants", (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $name)))
    Check "the button is there ($l)" ([bool]$b)
    $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep 4
    (Names) -join " / "
    Save-Screen "about-$l-2"
}

# The pomodoro's smallest tile.
Start-Process $new "--quit" -Wait
@"
import json, os, sqlite3
c = sqlite3.connect(os.environ['APPDATA'] + '/airybar/lucent.db')
v = [dict(instanceId=w, widgetId=w, span=s) for w, s in (('apps', 'auto'), ('pomodoro', '1x1'), ('stopwatch', '1x1'), ('clock', '1x1'))]
c.execute("insert or replace into kv(key, value, updated_at) values('layout', ?, 0)", (json.dumps(v),))
c.commit()
"@ | Set-Content layout.py -Encoding ascii
python layout.py
Start-Process $new "--hide-taskbar"
Start-Sleep 12
Save-Screen "pomodoro"
