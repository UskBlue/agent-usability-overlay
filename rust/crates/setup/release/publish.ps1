# Releases a new version, from any PC that has the key: tests it, builds it, signs it, and puts it on GitHub.
#   publish.ps1 -Version 27            all of it
#   publish.ps1 -Version 27 -Try       all but putting it on GitHub; the numbers in the files are set back
# First write what is new in NOTES.md, with "Version 27" in its first line, and commit all work.
param([Parameter(Mandatory)][int]$Version, [string]$Key = (Join-Path $env:USERPROFILE 'Agent Usability Overlay key\release.key'), [switch]$Try)
$ErrorActionPreference = 'Stop'
$rust = Split-Path (Split-Path (Split-Path $PSScriptRoot)); $project = Split-Path $rust; $made = Join-Path $rust 'target-release'
$utf8 = New-Object Text.UTF8Encoding $false
function Invoke-Git { $said = & git -C $project @args; if ($LASTEXITCODE) { throw "git $($args -join ' ') did not work." }; $said }
function Set-Text($file, $from, $to) {
    $path = Join-Path $project $file; $text = [IO.File]::ReadAllText($path)
    if ([regex]::Matches($text, $from).Count -ne 1) { throw "$file does not look as expected." }
    [IO.File]::WriteAllText($path, [regex]::Replace($text, $from, $to), $utf8)
}

# ---- Is all ready? ----
if (-not (Test-Path -LiteralPath $Key)) { throw "The key is not at $Key. Copy it there from your USB stick. Don't make a new one." }
if (Invoke-Git status --porcelain) { throw 'There are changes that are not committed.' }
if ((Get-Content "$PSScriptRoot\NOTES.md" -TotalCount 1) -notmatch "\bVersion $Version\b") { throw "Write what is new in NOTES.md first, with `"Version $Version`" in its first line." }
Invoke-Git fetch origin | Out-Null
& git -C $project merge-base --is-ancestor origin/main HEAD; if ($LASTEXITCODE) { throw 'GitHub has newer work. Pull that first.' }
if (Invoke-Git ls-remote --tags origin "refs/tags/v$Version") { throw "Version $Version is on GitHub already." }
$now = [int]([IO.File]::ReadAllText("$project\VERSION").Trim())
if ($Version -le $now) { throw "The version now is $now. The new one has to be higher." }

# Rust's GNU kind brings all it needs along. Folder names of this PC stay out of the program.
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
if (((& rustc -vV) -join "`n") -notmatch 'host: \S+-gnu') { $env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'; & rustup toolchain install $env:RUSTUP_TOOLCHAIN --profile minimal }
$out = Join-Path ([IO.Path]::GetTempPath()) ("overlay-release-" + [guid]::NewGuid().ToString('N')); New-Item -ItemType Directory $out | Out-Null
$is_done = $false
try {
    # ---- Make it ----
    Set-Text 'VERSION' '\d+' "$Version"
    Set-Text 'rust\crates\net\src\update.rs' 'pub const VERSION: u32 = \d+;' "pub const VERSION: u32 = $Version;"
    & cargo test --locked --workspace --manifest-path "$rust\Cargo.toml" --target-dir "$rust\target-app"; if ($LASTEXITCODE) { throw 'A test failed.' }
    $env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE\.cargo=cargo --remap-path-prefix=$env:USERPROFILE\.rustup=rustup --remap-path-prefix=$project=overlay"
    & cargo build --release --locked --manifest-path "$rust\Cargo.toml" --target-dir $made -p overlay-signer; if ($LASTEXITCODE) { throw 'It does not build.' }
    $sign = "$made\release\overlay-sign.exe"
    & $sign fits $Key; if ($LASTEXITCODE) { throw 'This is another key than the one the overlay knows.' }
    & "$PSScriptRoot\release.ps1" -Version $Version -Out "$out\made"
    $env:RUSTFLAGS = ''
    $files = "$out\made\assets"
    & $sign sign $Key "$files\overlay-release.json"; if ($LASTEXITCODE) { throw 'It could not be signed.' }
    & $sign check "$files\overlay-release.json"; if ($LASTEXITCODE) { throw 'The signature is not good.' }
    $exe = (Get-FileHash "$files\ClaudeUsage-windows-x86_64.exe").Hash
    Copy-Item "$out\made\agent-usability-overlay.zip" $files

    # For overlays up to version 24, which look there.
    Set-Text 'files\app\Update.cs' 'const int Version = \d+;' "const int Version = $Version;"
    Set-Text 'files\app\build.ps1' '\$version = \d+' "`$version = $Version"
    Set-Text 'files\app\build.ps1' "\`$sum = '[^']*'" "`$sum = '$exe'"
    if ($Try) { $to = Join-Path $rust "target\try-v$Version"; if (Test-Path -LiteralPath $to) { Remove-Item -LiteralPath $to -Recurse -Force }; New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null; Copy-Item $files $to -Recurse; Copy-Item "$project\files\app" "$to\for-24" -Recurse; "Only tried. The files are in $to"; return }

    # ---- Put it on GitHub ----
    Invoke-Git add VERSION rust/crates/net/src/update.rs files/app | Out-Null
    Invoke-Git commit -q -m "Version $Version"
    $is_done = $true
    Invoke-Git tag -a "v$Version" -m "Version $Version"
    Invoke-Git push -q origin "refs/tags/v$Version"
    # The files go on a branch of their own, beside the project's history, which the workflow deletes again.
    $branch = "$out\branch"; New-Item -ItemType Directory "$branch\files", "$branch\.github\workflows" | Out-Null
    Copy-Item "$files\*" "$branch\files"; Copy-Item "$PSScriptRoot\NOTES.md" $branch; Copy-Item "$project\.github\workflows\release.yml" "$branch\.github\workflows"
    $env:GIT_INDEX_FILE = "$out\index"
    Invoke-Git -c core.autocrlf=false -c core.safecrlf=false "--work-tree=$branch" add -A -f . | Out-Null
    $tree = Invoke-Git write-tree
    Remove-Item Env:GIT_INDEX_FILE
    $commit = Invoke-Git commit-tree $tree -m "The files of version $Version"
    Invoke-Git push -q origin "${commit}:refs/heads/release-files/v$Version"

    # ---- Is it there, as it was made? Only then does main tell the new number, and every overlay takes it. ----
    'Waiting for GitHub...'
    $home_page = [regex]::Match([IO.File]::ReadAllText("$rust\crates\model\src\lib.rs"), 'pub const HOME: &str = "([^"]+)"').Groups[1].Value
    $there = "$out\there"; New-Item -ItemType Directory $there | Out-Null
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $web = New-Object Net.WebClient; $is_there = $false
    for ($i = 0; $i -lt 40 -and -not $is_there; $i++) {
        Start-Sleep 15
        try { $web.DownloadFile("$home_page/releases/latest/download/overlay-release.json", "$there\overlay-release.json"); $is_there = ([IO.File]::ReadAllText("$there\overlay-release.json") | ConvertFrom-Json).version -eq $Version } catch { }
        # GitHub sometimes misses a branch that comes right after a tag.
        if ($i -eq 9 -and -not $is_there -and (Invoke-Git ls-remote origin "refs/heads/release-files/v$Version")) { Invoke-Git push -q origin ":refs/heads/release-files/v$Version"; Start-Sleep 5; Invoke-Git push -q origin "${commit}:refs/heads/release-files/v$Version" }
    }
    if (-not $is_there) { throw "The release is not there yet. Look at $home_page/actions. Nobody gets the new version before main is pushed." }
    foreach ($f in Get-ChildItem $files -File) {
        $web.DownloadFile("$home_page/releases/download/v$Version/$($f.Name)", "$there\$($f.Name)")
        if ((Get-FileHash "$there\$($f.Name)").Hash -ne (Get-FileHash $f.FullName).Hash) { throw "$($f.Name) on GitHub is not the one that was made." }
    }
    & $sign check "$there\overlay-release.json"; if ($LASTEXITCODE) { throw 'The signature on GitHub is not good.' }
    Invoke-Git push -q origin HEAD:main
    "Version $Version is out: $home_page/releases/tag/v$Version"
}
finally {
    $env:RUSTFLAGS = ''; Remove-Item Env:GIT_INDEX_FILE -ErrorAction SilentlyContinue
    if (-not $is_done) { & git -C $project checkout -q -- VERSION rust/crates/net/src/update.rs files/app }
    Remove-Item -LiteralPath $out -Recurse -Force -ErrorAction SilentlyContinue
}
