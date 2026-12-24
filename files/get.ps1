# Gets the newest overlay and installs it, over one that is there too. Settings are kept. To run it, in cmd or PowerShell:
#   powershell -c "irm https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/main/files/get.ps1 | iex"
& {
    $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
    $from = 'https://github.com/UskBlue/agent-usability-overlay/releases/latest/download/agent-usability-overlay.zip'
    $work = Join-Path ([IO.Path]::GetTempPath()) ('agent-overlay-' + [guid]::NewGuid().ToString('N'))
    try {
        New-Item -ItemType Directory $work | Out-Null
        Write-Host 'Getting the newest version...'
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        (New-Object Net.WebClient).DownloadFile($from, "$work\overlay.zip")
        Expand-Archive -LiteralPath "$work\overlay.zip" -DestinationPath "$work\overlay"
        $setup = Get-ChildItem -LiteralPath "$work\overlay" -Recurse -Filter 'overlay-setup.exe' | Select-Object -First 1
        if (-not $setup) { throw 'The download was not complete.' }
        & $setup.FullName install
    }
    catch { Write-Host "It did not work: $($_.Exception.Message)" -ForegroundColor Yellow; Write-Host 'Nothing was installed. Try again, or download the zip from the project page.' }
    finally { Set-Location $env:USERPROFILE; Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
}
