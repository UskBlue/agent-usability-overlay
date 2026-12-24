. (Join-Path $PSScriptRoot 'common.ps1')
Stop-Button
# Only the task that starts this copy.
$task = Get-ScheduledTask -TaskName $StartTask -ErrorAction SilentlyContinue
if ($task -and $task.Actions[0].Execute -eq $Exe) { Remove-ClaudeStart }
$claude = Find-ClaudeCode
if ($claude) {
    & $claude plugin uninstall $Mod | Out-Null
    & $claude plugin marketplace remove usage-button | Out-Null
}
foreach ($link in @($MenuLink, $StartLink) + $OldLinks) { if (Test-Path $link) { Remove-Item $link } }
# Only what Install put there, or the overlay wrote.
foreach ($name in 'mod', 'app\ClaudeUsage.cs', 'app\Buttons.cs', 'app\Look.cs', 'app\Extras.cs', 'app\Update.cs', 'app\Pcs.cs', 'app\choices.json', 'app\sync.json', 'app\pcs.json', 'app\last-error.txt', 'app\ClaudeUsage.exe', 'app\ClaudeUsage.old.exe', 'app\ClaudeUsage.new.exe', 'app\app.manifest', 'app\ClaudeUsage.exe.config', 'app\build.ps1', 'app\limits.json', 'app\history.json', 'app\linking-off', 'app\choices.json.old', 'app\choices.json.new', 'app\sync.json.old', 'app\sync.json.new', 'app\pcs.json.old', 'app\pcs.json.new') {
    $path = Join-Path $Target $name
    if (Test-Path $path) { Remove-Item $path -Recurse -Force }
}
# What the overlay and its mod kept beside Claude Code's own files.
$kept = Join-Path $env:USERPROFILE '.claude'
foreach ($path in (Join-Path $kept 'usage-button\request.json'), (Join-Path $kept 'usage-button\request.json.new'), (Join-Path $kept 'plugins\store\usage-button-feed_*.json')) {
    if (Test-Path $path) { Remove-Item $path -Force }
}
foreach ($folder in (Join-Path $Target 'app'), $Target, (Join-Path $kept 'usage-button')) {
    if ((Test-Path $folder) -and -not (Get-ChildItem $folder -Force)) { Remove-Item $folder }
}
Write-Host 'The overlay is removed.' -ForegroundColor Green
if (Test-Path (Join-Path $env:USERPROFILE 'Claude save points')) { Write-Host 'Your save points are still in "Claude save points" in your user folder.' }
exit 0