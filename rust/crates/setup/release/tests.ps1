# Runs every test, unless they all passed before on this PC with exactly the same files and the same Rust. publish.ps1 uses it.
# What passed last is in target-app\tests-passed.txt. Without that file, the tests run.
param([string]$Project = (Split-Path (Split-Path (Split-Path (Split-Path $PSScriptRoot)))))
$ErrorActionPreference = 'Stop'
$made = Join-Path $Project 'rust\target-app'; $passed = Join-Path $made 'tests-passed.txt'

# One line that is another one as soon as any file or Rust itself is. It is git's own checksum of all files as they are now, committed or not, in an index of its own.
function Get-State {
    $before = $env:GIT_INDEX_FILE; $env:GIT_INDEX_FILE = Join-Path ([IO.Path]::GetTempPath()) ('overlay-tests-' + [guid]::NewGuid().ToString('N'))
    try {
        & git -C $Project read-tree HEAD; if ($LASTEXITCODE) { throw 'git read-tree did not work.' }
        & git -C $Project -c core.safecrlf=false add -A . | Out-Null; if ($LASTEXITCODE) { throw 'git add did not work.' }
        $tree = & git -C $Project write-tree; if ($LASTEXITCODE) { throw 'git write-tree did not work.' }
    }
    finally { Remove-Item -LiteralPath $env:GIT_INDEX_FILE -Force -ErrorAction SilentlyContinue; $env:GIT_INDEX_FILE = $before }
    $rust = (& rustc -vV) -join ', '; if ($LASTEXITCODE) { throw 'Rust is not there.' }
    "$tree $rust"
}

$state = Get-State
if ((Test-Path -LiteralPath $passed) -and [IO.File]::ReadAllText($passed) -eq $state) { 'Nothing changed since all tests passed, so they are not run again.'; return }
Remove-Item -LiteralPath $passed -Force -ErrorAction SilentlyContinue
& cargo test --locked --workspace --manifest-path "$Project\rust\Cargo.toml" --target-dir $made; if ($LASTEXITCODE) { throw 'A test failed.' }
# A file that changed while they ran may not have been tested.
if ((Get-State) -eq $state) { New-Item -ItemType Directory -Force $made | Out-Null; [IO.File]::WriteAllText($passed, $state) }
