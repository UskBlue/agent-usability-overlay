# Builds the overlay and runs every test, four at a time. Everything is written to a new temporary folder.
# Shows nothing on the screen and leaves the installed overlay alone. One or more tests: run.ps1 -Only KeysTest,LinkTest
param([string[]]$Only = @())
$Only = @($Only | ForEach-Object { $_ -split ',' })
$app = Join-Path (Split-Path $PSScriptRoot) 'files\app'; $files = Split-Path $app
$play = Join-Path $env:TEMP "overlay-tests-$(Get-Random)"; New-Item -ItemType Directory "$play\build" | Out-Null
$net = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"; $names = 'ClaudeUsage', 'Buttons', 'Look', 'Extras', 'Update', 'Pcs'
Copy-Item "$app\*.cs", "$app\build.ps1", "$app\app.manifest" "$play\build"
& "$play\build\build.ps1"; if ($LASTEXITCODE) { 'The overlay does not build.'; exit 1 }
$q = Start-Process "$play\build\ClaudeUsage.exe" -ArgumentList '--sample', "`"$play\sample.png`"" -PassThru; [void]$q.Handle
$refs = 'WPF\PresentationFramework', 'WPF\PresentationCore', 'WPF\WindowsBase', 'WPF\UIAutomationClient', 'WPF\UIAutomationTypes', 'WPF\UIAutomationProvider', 'System.Xaml', 'System.Web.Extensions', 'System.IO.Compression', 'System.IO.Compression.FileSystem' | ForEach-Object { "`"/r:$net\$_.dll`"" }
$src = $names | ForEach-Object { "`"$app\$_.cs`"" }
# {0} is the test's own empty folder.
$all = @(@(
    @('WindowTest', ''), @('FlickerTest', ''), @('RamTest', ''), @('KeysTest', 'x'), @('EdgeTest', 'x'), @('PcsTest', '"{0}"'), @('CheckTest', '"{0}"'), @('UpdateTest', "`"$files`" `"{0}`""), @('ExtraTests', '"{0}\xt"'),
    @('Tests', "`"{0}`" `"$PSScriptRoot\made-up\chat.jsonl`" `"$PSScriptRoot\made-up`""), @('NumTest', ''), @('ProjectTest', ''), @('FoldTest', ''), @('GlowTest', ''), @('LifeTest', "`"$files`" `"{0}`""),
    @('GuardTest', '"{0}\w"'), @('HandTest', '"{0}\w"'), @('MineTest', '"{0}\w"'), @('LinkTest', '"{0}"'), @('PartsTest', '"{0}\w"')) | Where-Object { -not $Only -or $_[0] -in $Only })
function Wait-Slot($list, $most) { while (@($list | Where-Object { -not $_.P.HasExited }).Count -ge $most) { Start-Sleep -Milliseconds 100 } }
$made = @(); foreach ($a in $all) {
    Wait-Slot $made 4; $d = "$play\$($a[0])"; New-Item -ItemType Directory $d | Out-Null
    $t = [IO.File]::ReadAllText("$PSScriptRoot\$($a[0]).cs"); $at = [regex]::Match($t, 'static int Main').Index
    $main = ([regex]'(?m)(?:^\s*|;)(?:static\s+)?class (\w+)').Matches($t.Substring(0, $at)) | ForEach-Object { $_.Groups[1].Value } | Select-Object -Last 1
    $p = Start-Process "$net\csc.exe" -ArgumentList (@('/nologo', '/codepage:65001', '/target:exe', "/main:$main", "`"/out:$d\$($a[0]).exe`"") + $refs + $src + "`"$PSScriptRoot\$($a[0]).cs`"") -RedirectStandardOutput "$d\csc.txt" -WindowStyle Hidden -PassThru; [void]$p.Handle
    $made += [pscustomobject]@{ P = $p; A = $a; D = $d } }
Wait-Slot $made 1
$bad = 0; $run = @(); foreach ($x in $made) {
    if (-not (Test-Path "$($x.D)\$($x.A[0]).exe")) { "$($x.A[0]) DOES NOT COMPILE"; Get-Content "$($x.D)\csc.txt" | Select-String 'error' | Select-Object -First 5; $bad++; continue }
    Wait-Slot $run 4; $arg = $x.A[1] -f $x.D
    $s = @{ FilePath = "$($x.D)\$($x.A[0]).exe"; WorkingDirectory = $x.D; RedirectStandardOutput = "$($x.D)\out.txt"; RedirectStandardError = "$($x.D)\err.txt"; WindowStyle = 'Hidden'; PassThru = $true }; if ($arg) { $s.ArgumentList = $arg }
    $p = Start-Process @s; [void]$p.Handle; $run += [pscustomobject]@{ P = $p; N = $x.A[0]; D = $x.D } }
foreach ($r in $run) {
    if (-not $r.P.WaitForExit(97000)) { $r.P.Kill(); "$($r.N) took too long"; $bad++ }
    $o = @(Get-Content "$($r.D)\out.txt" -Encoding Default); "$($r.N): $(@($o -match '^\s*ok').Count) ok, exit $($r.P.ExitCode)"; if ($r.P.ExitCode) { $bad++ }
    $o | Where-Object { $_ -match '^\s*FAIL' -or $r.N -eq 'WindowTest' }; Get-Content "$($r.D)\err.txt" | Select-Object -First 5 }
if (-not $q.WaitForExit(10000) -or $q.ExitCode -or -not (Test-Path "$play\sample.png")) { 'The picture was not drawn.'; $bad++ }
if ($bad) { "$bad FAILED"; exit 1 }
"All $($run.Count) test programs pass. Picture of all menus: $play\sample.png"
