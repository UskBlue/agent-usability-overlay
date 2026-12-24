# Makes the folder to hand out, its zip, and the files for a release on GitHub. Puts nothing online and changes nothing on this PC but -Out.
# release.ps1 -Version 25 -Out C:\somewhere\new
# -Program and -Setup: finished programs, in place of building them.
param([Parameter(Mandatory)][int]$Version, [Parameter(Mandatory)][string]$Out, [string]$Program, [string]$Setup)
$ErrorActionPreference = 'Stop'
$rust = Split-Path (Split-Path (Split-Path $PSScriptRoot)); $project = Split-Path $rust; $mod = Join-Path $project 'files\mod'
if (Test-Path -LiteralPath $Out) { throw "$Out is there already. Give a new folder." }

# The version is told by the net crate. Two different numbers would make every PC update again and again.
$told = [regex]::Match([IO.File]::ReadAllText("$rust\crates\net\src\update.rs"), 'pub const VERSION: u32 = (\d+);').Groups[1].Value
if ($told -ne "$Version") { throw "crates\net\src\update.rs says version $told, not $Version. Change it there first." }

if (-not $Program -or -not $Setup) {
    $made = Join-Path $rust 'target-release'
    & cargo build --release --locked --manifest-path "$rust\Cargo.toml" --target-dir $made -p overlay-app -p overlay-setup
    if ($LASTEXITCODE) { throw 'It does not build.' }
    if (-not $Program) { $Program = "$made\release\overlay-app.exe" }
    if (-not $Setup) { $Setup = "$made\release\overlay-setup.exe" }
}

$top = Join-Path $Out 'Claude Usability Overlay'; $files = Join-Path $top 'files'; $assets = Join-Path $Out 'assets'
New-Item -ItemType Directory "$files\app", $assets | Out-Null
Copy-Item "$PSScriptRoot\*.cmd", "$project\README.md", "$project\LICENSE" $top
Copy-Item -LiteralPath $Setup "$files\overlay-setup.exe"
Copy-Item -LiteralPath $Program "$files\app\ClaudeUsage.exe"
Copy-Item -LiteralPath $mod $files -Recurse

# The licences of the libraries inside the program want their text to come along.
$all = (& cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-gnu --manifest-path "$rust\Cargo.toml") -join '' | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'The list of libraries could not be read.' }
$text = foreach ($p in $all.packages | Where-Object source | Sort-Object name, version) {
    "==== $($p.name) $($p.version), $($p.license), $($p.repository)"
    Get-ChildItem -LiteralPath (Split-Path $p.manifest_path) -File | Where-Object Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)' | ForEach-Object { [IO.File]::ReadAllText($_.FullName) }
}
[IO.File]::WriteAllText("$top\LIBRARIES.txt", ($text -join "`r`n"), (New-Object Text.UTF8Encoding $false))
Compress-Archive -LiteralPath $top -DestinationPath "$Out\claude-usability-overlay.zip"

# What Sync takes: see crates\net\NET.md. Each file under a name of its own, with its size and SHA-256.
$list = foreach ($f in Get-ChildItem "$files\app", "$files\mod" -Recurse -File) {
    $at = $f.FullName.Substring($files.Length + 1).Replace('\', '/')
    $asset = if ($at -eq 'app/ClaudeUsage.exe') { 'ClaudeUsage-windows-x86_64.exe' } else { $at.Replace('/', '-') -replace '-\.', '-' }
    Copy-Item -LiteralPath $f.FullName "$assets\$asset"
    [ordered]@{ platform = $(if ($at -like 'app/*') { 'windows-x86_64' } else { 'any' }); at = $at; asset = $asset; size = $f.Length; sha256 = (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLower() }
}
$text = [ordered]@{ version = $Version; files = @($list) } | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText("$assets\overlay-release.json", $text, (New-Object Text.UTF8Encoding $false))

"To hand out:        $Out\claude-usability-overlay.zip"
"For the release:    $assets"
"Still to do by you: sign overlay-release.json as overlay-release.json.sig, make the release v$Version with all files of that folder and the zip."
