. (Join-Path $PSScriptRoot 'common.ps1')
Stop-Button
$claude = Find-ClaudeCode
if ($claude) {
    & $claude plugin uninstall $Mod | Out-Null
    & $claude plugin marketplace remove usage-button | Out-Null
}
foreach ($link in @($MenuLink, $StartLink) + $OldLinks) { if (Test-Path $link) { Remove-Item $link } }
# Only what Install put there, or the button wrote.
foreach ($name in 'mod', 'app\ClaudeUsage.cs', 'app\Buttons.cs', 'app\Look.cs', 'app\Extras.cs', 'app\choices.json', 'app\sync.json', 'app\ClaudeUsage.exe', 'app\app.manifest', 'app\build.ps1', 'app\limits.json', 'app\history.json', 'app\linking-off') {
    $path = Join-Path $Target $name
    if (Test-Path $path) { Remove-Item $path -Recurse -Force }
}
foreach ($folder in (Join-Path $Target 'app'), $Target) {
    if ((Test-Path $folder) -and -not (Get-ChildItem $folder -Force)) { Remove-Item $folder }
}
Write-Host 'The buttons are removed. Your save points are still in "Claude save points" in your user folder.' -ForegroundColor Green
exit 0