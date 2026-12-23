$Target = Join-Path $env:USERPROFILE 'UsageButton'
$Exe = Join-Path $Target 'app\ClaudeUsage.exe'
$Mod = 'usage-button-feed@usage-button'
$MenuLink = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Claude Usability Overlay.lnk'
$StartLink = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup\Claude Usability Overlay.lnk'
# From an earlier version, under its old name.
$OldLinks = (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Usage button for Claude.lnk'), (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup\Usage button for Claude.lnk')

# Claude Code's own program, which the Claude app downloads the first time its Code tab is used.
function Find-ClaudeCode {
    $folders = @(
        "$env:LOCALAPPDATA\Claude-Data\*\claude-code\*\*\claude.exe", "$env:LOCALAPPDATA\Claude-Data\*\claude-code\*\claude.exe",
        "$env:APPDATA\Claude\claude-code\*\*\claude.exe", "$env:APPDATA\Claude\claude-code\*\claude.exe",
        "$env:LOCALAPPDATA\Packages\Claude_*\LocalCache\Roaming\Claude\claude-code\*\*\claude.exe",
        "$env:LOCALAPPDATA\Packages\Claude_*\LocalCache\Roaming\Claude\claude-code\*\claude.exe")
    $found = Get-ChildItem $folders -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($found) { return $found.FullName }
    $command = Get-Command claude -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($command) { return $command.Source }
}

function Stop-Button {
    $running = @(Get-Process ClaudeUsage -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe })
    if ($running) { $running | Stop-Process -Force; Start-Sleep 1 }
}