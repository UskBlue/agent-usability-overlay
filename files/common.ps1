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

# Windows writes down in its event log when the Claude app starts. This task starts the buttons from that,
# so nothing runs until then. The buttons close by themselves when Claude has closed.
$StartTask = 'Claude Usability Overlay'
function Add-ClaudeStart($program) {
    $me = [Security.SecurityElement]::Escape([Security.Principal.WindowsIdentity]::GetCurrent().Name)
    $what = [Security.SecurityElement]::Escape($program)
    $where = [Security.SecurityElement]::Escape((Split-Path $program))
    $query = [Security.SecurityElement]::Escape("<QueryList><Query Id='0' Path='Microsoft-Windows-AppModel-Runtime/Admin'><Select Path='Microsoft-Windows-AppModel-Runtime/Admin'>*[System[EventID=201]] and *[EventData[Data[@Name='ApplicationName']='Claude_pzs8sxrjxfjjc!Claude']]</Select></Query></QueryList>")
    $xml = @"
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts the Claude Usability Overlay when the Claude app starts.</Description></RegistrationInfo>
  <Triggers><EventTrigger><Subscription>$query</Subscription></EventTrigger></Triggers>
  <Principals><Principal id="Me"><UserId>$me</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
  <Actions Context="Me"><Exec><Command>$what</Command><WorkingDirectory>$where</WorkingDirectory></Exec></Actions>
</Task>
"@
    try { Register-ScheduledTask -TaskName $StartTask -Xml $xml -Force -ErrorAction Stop | Out-Null; return $true } catch { return $false }
}
function Remove-ClaudeStart {
    if (Get-ScheduledTask -TaskName $StartTask -ErrorAction SilentlyContinue) { Unregister-ScheduledTask -TaskName $StartTask -Confirm:$false }
}

function Stop-Button {
    $running = @(Get-Process ClaudeUsage -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe })
    if ($running) { $running | Stop-Process -Force; Start-Sleep 1 }
}