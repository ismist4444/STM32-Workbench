# Run from a fresh unpacked copy. No elevation or system PATH changes.
[CmdletBinding()]
param([string]$Cache = (Join-Path $PSScriptRoot 'downloads'))
$ErrorActionPreference='Stop'
$tar=Join-Path $env:SystemRoot 'System32/tar.exe'
$root=Join-Path $PSScriptRoot 'tools'
if (Test-Path -LiteralPath $root) { throw "tools already exists. Use a fresh directory." }
$work=Join-Path $PSScriptRoot ('.setup-'+[guid]::NewGuid().ToString('N').Substring(0,8))
New-Item -ItemType Directory -Path $work | Out-Null
if (!(Test-Path -LiteralPath $Cache)) { New-Item -ItemType Directory -Path $Cache | Out-Null }
$Cache=(Resolve-Path -LiteralPath $Cache).Path
function Install-WorkbenchDependency([string]$Component,[string]$Url,[string]$Hash,[string]$Folder,[string]$Check) {
    $file=Join-Path $Cache ($Component+'.zip')
    if (!(Test-Path -LiteralPath $file)) {
        Write-Host "Downloading $Url"
        $part=Join-Path $work ($Component+'.part')
        & "$env:SystemRoot/System32/curl.exe" --fail --show-error --location --retry 2 --proto '=https' --proto-redir '=https' --output $part $Url
        if ($LASTEXITCODE -ne 0) { throw "Download failed for $Component" }
        if ((Get-FileHash -LiteralPath $part -Algorithm SHA256).Hash -ne $Hash) { throw "Download hash mismatch: $Component" }
        Move-Item -LiteralPath $part -Destination $file
    }
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $Hash) { throw "Cache hash mismatch: $file" }
    Write-Host "SHA256 verified. Extracting $Component..."
    $src=Join-Path $work $Component
    New-Item -ItemType Directory -Path $src | Out-Null
    & $tar -xf $file -C $src --strip-components 1
    if ($LASTEXITCODE -ne 0) { throw "Could not unpack $Component. Try a shorter path." }
    if (!(Test-Path -LiteralPath (Join-Path $src $Check) -PathType Leaf)) { throw "Unexpected layout: $Component" }

}
Install-WorkbenchDependency 'gcc' 'https://github.com/xpack-dev-tools/arm-none-eabi-gcc-xpack/releases/download/v15.2.1-1.1/xpack-arm-none-eabi-gcc-15.2.1-1.1-win32-x64.zip' 'bae6a3d1667697ce750c3b13d6d26d80973ecedc2cc87bf04869e83447fd93ea' 'xpack-arm-none-eabi-gcc-15.2.1-1.1' 'bin/arm-none-eabi-gcc.exe'
Install-WorkbenchDependency 'openocd' 'https://github.com/xpack-dev-tools/openocd-xpack/releases/download/v0.12.0-7/xpack-openocd-0.12.0-7-win32-x64.zip' '6bfd3c97135aafef8affc9af1acf34fd0e2b9ca26044506f6abd7f95b7630052' 'xpack-openocd-0.12.0-7' 'bin/openocd.exe'
Rename-Item -LiteralPath $work -NewName 'tools'
Write-Host 'Ready. Start stm32-workbench.exe. Keep downloads only for offline reuse.'
