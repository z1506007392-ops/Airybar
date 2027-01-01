. ./scripts/test-lib.ps1
if (-not (Test-Path "C:\Program Files (x86)\NSIS\makensis.exe")) { choco install nsis -y --no-progress }
$s = [IO.File]::ReadAllText("$pwd\packaging\nsis\installer.nsi")
$s = (($s -split "`n") | Where-Object { $_ -notmatch 'LANG_ENGLISH|MUI_LANGUAGE "English"' }) -join "`n"
[IO.File]::WriteAllText("$pwd\packaging\nsis\zh.nsi", $s, (New-Object Text.UTF8Encoding $false))
$exe = (Get-ChildItem setup -Recurse -Filter "*.exe")[0].FullName
Start-Process $exe "/S" -Wait
Copy-Item $new app.exe
& "C:\Program Files (x86)\NSIS\makensis.exe" /V2 /INPUTCHARSET UTF8 /DVERSION=1.0.4 "/DEXE=$pwd\app.exe" "/DOUTFILE=$pwd\zh.exe" "$pwd\packaging\nsis\zh.nsi"
Start-Process .\zh.exe "/S" -Wait
Start-Process "$env:LOCALAPPDATA\Airybar\uninstall.exe"
Start-Sleep 5
Save-Screen "6-uninstall-zh"
