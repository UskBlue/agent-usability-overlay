# Installs for the person who runs it, without administrator rights.
param([switch]$NoQuestions)
. (Join-Path $PSScriptRoot 'common.ps1')

Write-Host ''
Write-Host 'Claude Usability Overlay' -ForegroundColor Cyan
Write-Host ''

if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'app\ClaudeUsage.cs'))) {
    Write-Host 'Some files are missing. Right-click the zip, choose Extract All, and run Install from the new folder.' -ForegroundColor Yellow
    exit 1
}
if (-not (Test-Path "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe")) {
    Write-Host 'This needs 64-bit Windows 10 or 11 with .NET Framework 4, which is normally built in.' -ForegroundColor Yellow
    exit 1
}
$claude = Find-ClaudeCode
if (-not $claude) {
    Write-Host 'Claude Code was not found on this PC.' -ForegroundColor Yellow
    Write-Host 'Open the Claude app, go to the Code tab, start one chat there, and then run Install again.'
    exit 1
}

Write-Host '1 of 3  Building the overlay...'
Stop-Button
New-Item -ItemType Directory -Force (Join-Path $Target 'app') | Out-Null
$old = Join-Path $Target 'mod'
if (Test-Path $old) { Remove-Item $old -Recurse -Force }
$isNew = -not (Test-Path $Exe)
Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'app') | Copy-Item -Destination (Join-Path $Target 'app') -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'mod') $Target -Recurse -Force
# Linking with another PC is off until the person turns it on.
if ($isNew) { New-Item -ItemType File -Force (Join-Path $Target 'app\linking-off') | Out-Null }
& (Join-Path $Target 'app\build.ps1')
if ($LASTEXITCODE -ne 0) { Write-Host 'The overlay could not be built. Nothing was started.' -ForegroundColor Yellow; exit 1 }

Write-Host '2 of 3  Adding the mod that reads your limits...'
$isFed = $false
& $claude plugin validate (Join-Path $Target 'mod\usage-button-feed') | Out-Null
if ($LASTEXITCODE -eq 0) {
    & $claude plugin marketplace add (Join-Path $Target 'mod') | Out-Null
    if ($LASTEXITCODE -ne 0) { & $claude plugin marketplace update usage-button | Out-Null }
    & $claude plugin install $Mod --scope user | Out-Null
    & $claude plugin update $Mod | Out-Null
    $isFed = ((& $claude plugin list) -join "`n").Contains($Mod)
}

Write-Host '3 of 3  Starting it...'
# WScript.Shell's shortcuts fail on names in other alphabets. These do not, but start from an empty file.
$shell = New-Object -ComObject Shell.Application
function Save-Link($path) {
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    [IO.File]::WriteAllBytes($path, @())
    $link = $shell.NameSpace((Split-Path $path)).ParseName((Split-Path $path -Leaf)).GetLink
    $link.Path = $Exe
    $link.WorkingDirectory = Split-Path $Exe
    $link.Save()
}
foreach ($link in $OldLinks) { if (Test-Path $link) { Remove-Item $link } }
Save-Link $MenuLink
# Not with Windows, as an earlier version could.
if (Test-Path $StartLink) { Remove-Item $StartLink }
$isStarted = $false
if (-not $NoQuestions) {
    # Windows only writes down the start of the Claude app when it is installed as a Windows app package, as it is now.
    $isStarted = (Add-ClaudeStart $Exe) -and (Get-AppxPackage Claude -ErrorAction SilentlyContinue)
    Start-Process $Exe
}

Write-Host ''
if ($isFed) {
    Write-Host 'Done. Look at the top of the Claude window.' -ForegroundColor Green
    Write-Host 'Your limits show once a NEW Code chat has replied. Chats already open do not have the mod.'
} else {
    Write-Host 'The overlay works, but the mod could not be added, so it cannot show your limits or send prompts.' -ForegroundColor Yellow
    Write-Host 'Your Claude app is probably older than the mod needs. Update Claude, then run Install again.'
}
if ($isStarted) { Write-Host 'It starts when Claude starts, and closes when Claude closes.' }
elseif (-not $NoQuestions) { Write-Host 'It could not be set to start with Claude on this PC. Start it from the Start menu.' -ForegroundColor Yellow }
Write-Host 'If the overlay is not running, find "Claude Usability Overlay" in the Start menu.'
Write-Host ''
exit 0