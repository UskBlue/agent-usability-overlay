# Builds the overlay from the source here, and lets its own setup program do the rest. No administrator rights.
param([ValidateSet('install', 'uninstall')][string]$What = 'install', [switch]$DryRun)
$project = Split-Path $PSScriptRoot
$rust = Join-Path $project 'rust'
if (-not (Test-Path -LiteralPath (Join-Path $rust 'Cargo.toml')) -or -not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'mod\usage-button-feed'))) {
    Write-Host 'Some files are missing. Right-click the zip, choose Extract All, and run this from the new folder.' -ForegroundColor Yellow
    exit 1
}
$cargo = (Get-Command cargo.exe -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
if (-not (Test-Path -LiteralPath $cargo)) {
    Write-Host 'This needs Rust, to build the overlay on your PC.' -ForegroundColor Yellow
    Write-Host 'Get it from https://rustup.rs and then run this again.'
    exit 1
}
Write-Host 'Building the overlay. The first time takes a few minutes...'
$made = Join-Path $rust 'target\release'
$parts = if ($What -eq 'install') { '-p', 'overlay-app', '-p', 'overlay-setup' } else { '-p', 'overlay-setup' }
# Rust's usual kind for Windows needs Microsoft's build tools. The GNU kind brings all it needs.
$rustup = Join-Path (Split-Path $cargo) 'rustup.exe'
$isGnu = ((& (Join-Path (Split-Path $cargo) 'rustc.exe') -vV) -join "`n") -match 'host: \S+-gnu'
$run = if ($isGnu -or -not (Test-Path -LiteralPath $rustup)) { @($cargo) } else { @($rustup, 'run', '--install', 'stable-x86_64-pc-windows-gnu', 'cargo') }
$first, $others = $run
& $first @others build --release --locked --manifest-path (Join-Path $rust 'Cargo.toml') --target-dir (Join-Path $rust 'target') @parts
if ($LASTEXITCODE -ne 0) { Write-Host 'The overlay could not be built. Nothing was changed.' -ForegroundColor Yellow; exit 1 }

# As the setup program wants it: the finished overlay and the mod beside each other.
$ready = Join-Path $rust 'target\ready'
if (Test-Path -LiteralPath $ready) { Remove-Item -LiteralPath $ready -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $ready 'app') | Out-Null
if ($What -eq 'install') { Copy-Item -LiteralPath (Join-Path $made 'overlay-app.exe') (Join-Path $ready 'app\ClaudeUsage.exe') }
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'mod') $ready -Recurse
$say = @($What)
if ($What -eq 'install') { $say += '--from', $ready }
if ($DryRun) { $say += '--dry-run' }
& (Join-Path $made 'overlay-setup.exe') @say
exit $LASTEXITCODE
