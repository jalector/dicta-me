# Imprime la ruta del msedgedriver de la misma versión que WebView2 (ADR 0026). Si no
# está en `.cache/`, lo baja; si ya está, no usa la red.
#
# El archivo lleva BOM: sin él, Windows PowerShell 5.1 lee mal los acentos.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

# WebView2 se instala para todo el equipo o solo para la persona.
$client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$version = "HKLM:\SOFTWARE\WOW6432Node\$client", "HKCU:\Software\$client" |
    Where-Object { Test-Path $_ } |
    ForEach-Object { (Get-ItemProperty $_).pv } |
    Where-Object { $_ -and $_ -ne '0.0.0.0' } |
    Select-Object -First 1
if (-not $version) {
    throw 'No se encontró la versión de WebView2 en el registro.'
}

$folder = Join-Path $PSScriptRoot ".cache\$version"
$driver = Join-Path $folder 'msedgedriver.exe'
if (-not (Test-Path $driver)) {
    New-Item -ItemType Directory -Force $folder | Out-Null
    $zip = Join-Path $folder 'edgedriver.zip'
    $download = Join-Path $folder 'descarga.exe'
    Invoke-WebRequest "https://msedgedriver.microsoft.com/$version/edgedriver_win64.zip" -OutFile $zip -UseBasicParsing

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $entry = $archive.GetEntry('msedgedriver.exe')
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $download, $true)
    } finally {
        $archive.Dispose()
    }
    Remove-Item $zip

    $signature = Get-AuthenticodeSignature $download
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notlike '*O=Microsoft Corporation*') {
        Remove-Item $download
        throw 'El msedgedriver descargado no tiene una firma válida de Microsoft.'
    }

    # El nombre final aparece solo con el archivo completo.
    Move-Item $download $driver
}
Write-Output $driver
