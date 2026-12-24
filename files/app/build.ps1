# Run by overlays up to version 24 when they update: puts the finished program of the newest version beside this file. See README.md.
$ErrorActionPreference = 'Stop'
$version = 24
$sum = ''
$from = "https://github.com/UskBlue/agent-usability-overlay/releases/download/v$version/ClaudeUsage-windows-x86_64.exe"
$fresh = Join-Path $PSScriptRoot 'ClaudeUsage.fresh'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
(New-Object Net.WebClient).DownloadFile($from, $fresh)
# Without the program the old overlay says that nothing was changed, and goes on as it was.
if ((Get-FileHash -LiteralPath $fresh -Algorithm SHA256).Hash -ne $sum) { Remove-Item -LiteralPath $fresh; exit 1 }
Move-Item -LiteralPath $fresh (Join-Path $PSScriptRoot 'ClaudeUsage.exe') -Force
