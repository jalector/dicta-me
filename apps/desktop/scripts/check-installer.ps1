# Comprueba el instalador antes de publicarlo (RNF-07, ADR 0029 y ADR 0032): que mida 50 MB
# o menos, y que la app no pida librerías de C++ que un Windows recién instalado no trae.
#
# Uso, desde la raíz: `pnpm --dir apps/desktop release:check`, después de `release:build`.
#
# El archivo lleva BOM: sin él, Windows PowerShell 5.1 lee mal los acentos.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$maxSize = 50MB
$forbidden = '^(MSVCP|VCRUNTIME|VCOMP)'

# La versión y la carpeta salen de Cargo, así que sirve también con `CARGO_TARGET_DIR`.
$manifest = Join-Path $PSScriptRoot '..\src-tauri\Cargo.toml'
$metadata = cargo metadata --no-deps --locked --format-version 1 --manifest-path $manifest | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata falló.' }
$version = ($metadata.packages | Where-Object { $_.name -eq 'dicta-desktop' }).version
$release = Join-Path $metadata.target_directory 'release'

$installer = Join-Path $release "bundle\nsis\dicta-me_${version}_x64-setup.exe"
$app = Join-Path $release 'dicta-desktop.exe'
foreach ($file in $installer, $app) {
    if (-not (Test-Path $file)) { throw "Falta $file. Corre antes release:build." }
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$dumpbin = & $vswhere -latest -products * -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -Last 1
if (-not $dumpbin) { throw 'No se encontró dumpbin.exe. Viene con Visual Studio Build Tools.' }

$dlls = & $dumpbin /nologo /dependents $app |
    ForEach-Object { $_.Trim() } |
    Where-Object { $_ -match '^\S+\.dll$' }
if ($LASTEXITCODE -ne 0) { throw 'dumpbin falló.' }
# Todo ejecutable de Windows usa KERNEL32. Sin ella, la lista no se leyó bien.
if ($dlls -notcontains 'KERNEL32.dll') { throw 'No se pudieron leer las DLL del ejecutable.' }

$size = (Get-Item $installer).Length
$missing = @($dlls | Where-Object { $_ -match $forbidden })
$failed = $false

'{0}: {1:N1} MB (límite {2:N0} MB)' -f (Split-Path $installer -Leaf), ($size / 1MB), ($maxSize / 1MB)
if ($size -gt $maxSize) {
    'FALLA: el instalador pasa del límite.'
    $failed = $true
}

"DLL del ejecutable: $($dlls.Count)"
if ($missing) {
    "FALLA: un Windows recién instalado no trae $($missing -join ', ')."
    $failed = $true
}

if ($failed) { exit 1 }
'El instalador pasa.'
