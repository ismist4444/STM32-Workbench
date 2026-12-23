[CmdletBinding()]
param([string]$Runtime, [switch]$Offline)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$out=Join-Path $root 'out'
if (Test-Path -LiteralPath $out) { throw "Move the old out folder before rebuilding. Its projects will not be overwritten." }
if ($Runtime) {
    $Runtime=(Resolve-Path -LiteralPath $Runtime).Path
    foreach ($entry in 'python.exe','unicorn','unicorn-source.zip','LICENSE.txt') {
        if (!(Test-Path -LiteralPath (Join-Path $Runtime $entry))) { throw "Incomplete simulation runtime. Missing $entry" }
    }
}
Push-Location -LiteralPath $root
try {
    $flags=@('build','--locked','--release','--manifest-path','app/Cargo.toml')
    if ($Offline) { $flags+='--offline' }
    & cargo @flags
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed." }
    $target=if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'app/target' }
    New-Item -ItemType Directory -Path (Join-Path $out 'templates') | Out-Null
    Copy-Item -LiteralPath (Join-Path $target 'release/stm32-workbench.exe') -Destination $out
    New-Item -ItemType File -Path (Join-Path $out 'stm32.portable') | Out-Null
    Copy-Item -LiteralPath 'templates/pc13' -Destination (Join-Path $out 'templates/stm32f103') -Recurse
    foreach ($n in 'Tasks','FreeRTOS','WORKBENCH-MIT.txt') { Copy-Item -LiteralPath "templates/$n" -Destination "$out/templates" -Recurse }
    foreach ($n in 'examples','docs','scripts/Setup-Tools.ps1','scripts/Setup-Tools.cmd','licenses','LICENSE','THIRD_PARTY_NOTICES.md','CHANGELOG.md') { Copy-Item -LiteralPath $n -Destination $out -Recurse }
    if ($Runtime) { Copy-Item -LiteralPath $Runtime -Destination "$out/simulation" -Recurse }
    else { New-Item -ItemType Directory -Path "$out/simulation" | Out-Null }
    Get-ChildItem -LiteralPath 'simulation' -File | Copy-Item -Destination "$out/simulation" -Force
    Write-Host 'Ready in out/. Run Setup-Tools.cmd there before first use.'
} finally { Pop-Location }
