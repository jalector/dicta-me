# Mide la memoria y la CPU de la copia de prueba con el modelo preciso (RNF-05, ADR 0027).
# Termina con código 1 si alguna pasa del límite.
#
# El archivo lleva BOM: sin él, Windows PowerShell 5.1 lee mal los acentos.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$maxCpuPercent = 2
$maxMemoryMb = 1536
# La laptop de RNF-01 tiene 4 núcleos.
$cores = 4
$settleSeconds = 10
$idleSeconds = 60
$dictations = 3
$sampleMs = 100
$timeoutSeconds = 60

$repository = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$exe = Join-Path $repository 'target\release\dicta-desktop.exe'
$identifier = 'io.github.jalector.dictame'
$dataDir = Join-Path $env:APPDATA "$identifier.e2e"
$history = Join-Path $dataDir 'history.json'

function Test-IsTestCopy([string]$Path) {
    (Test-Path $Path) -and
        [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Path)).Contains("$identifier.e2e")
}

function Assert-TestCopy {
    # La app normal se compila en la misma ruta, y usaría los datos de la persona.
    if (-not (Test-IsTestCopy $exe)) {
        throw "$exe no es la copia de prueba. Compílala con: pnpm --dir apps/desktop e2e:build"
    }
    # Con otra abierta, también una de `target\debug`, la nueva se cerraría sola.
    foreach ($process in Get-Process dicta-desktop -ErrorAction SilentlyContinue) {
        if (Test-IsTestCopy $process.Path) {
            throw "Ya hay una copia de prueba abierta ($($process.Path)). Ciérrala desde la bandeja y vuelve a medir."
        }
    }
}

# Lo mismo que `prepareData` en `app.ts`, con el modelo preciso.
function Initialize-Data {
    $models = Join-Path $dataDir 'models'
    New-Item -ItemType Directory -Force $models | Out-Null
    foreach ($model in 'ggml-small-q5_1.bin', 'ggml-silero-v6.2.0.bin') {
        $source = Join-Path $env:APPDATA "$identifier\models\$model"
        $target = Join-Path $models $model
        if (Test-Path $target) { continue }
        if (-not (Test-Path $source)) {
            throw "Falta $model. Descárgalo en dicta-me, en Ajustes, en la pestaña Modelo."
        }
        Copy-Item $source $target
    }
    Copy-Item (Join-Path $repository 'crates\dicta-adapters\tests\fixtures\quijote-10s.wav') (Join-Path $dataDir 'e2e.wav')

    # El mismo atajo que pulsa `keys.ps1`. `WriteAllText` no pone BOM.
    $settings = '{"version":1,"hotkey":"Ctrl+Alt+F11","mode":"hold","microphone":null,"model":"accurate","dictionary":[]}'
    [IO.File]::WriteAllText((Join-Path $dataDir 'settings.json'), $settings)
    Remove-Item $history -ErrorAction SilentlyContinue
}

# Procesos de la copia de prueba: `dicta-desktop.exe` y sus descendientes de WebView2.
# Preguntar a Windows quién abrió a quién tarda más que una lectura, así que solo se
# repite cuando aparece un proceso nuevo.
$parents = @{}
function Get-CopyProcess([int]$Root) {
    $all = @(Get-Process dicta-desktop, msedgewebview2 -ErrorAction SilentlyContinue)
    if ($all | Where-Object { -not $parents.ContainsKey($_.Id) }) {
        Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId |
            ForEach-Object { $parents[[int]$_.ProcessId] = [int]$_.ParentProcessId }
    }
    foreach ($process in $all) {
        $id = $process.Id
        if ($id -ne $Root -and $process.ProcessName -ne 'msedgewebview2') { continue }
        for ($depth = 0; $id -and $id -ne $Root -and $depth -lt 10; $depth++) { $id = $parents[$id] }
        if ($id -eq $Root) { $process }
    }
}

# Segundos de CPU que cada proceso ha usado desde que abrió.
function Get-CpuSeconds([int]$Root) {
    $seconds = @{}
    foreach ($process in Get-CopyProcess $Root) { $seconds[$process.Id] = $process.TotalProcessorTime.TotalSeconds }
    $seconds
}

function Measure-IdleCpu([int]$Root) {
    Start-Sleep -Seconds $settleSeconds
    $before = Get-CpuSeconds $Root
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $idleSeconds
    $after = Get-CpuSeconds $Root
    $used = 0
    foreach ($id in $after.Keys) { $used += $after[$id] - [double]$before[$id] }
    100 * $used / $clock.Elapsed.TotalSeconds / $cores
}

function Get-PrivateMb([int]$Root) {
    (Get-CopyProcess $Root | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
}

# Dicta con teclas reales y devuelve el máximo de la memoria privada. El texto se pega en
# los ajustes, sin ningún campo elegido, y se pierde.
function Measure-DictationMemory([int]$Root) {
    $peak = 0
    foreach ($i in 1..$dictations) {
        # No se abre el archivo: la app no podría reemplazarlo mientras tanto.
        $saved = [IO.File]::GetLastWriteTimeUtc($history)
        $keys = Start-Process powershell.exe -NoNewWindow -PassThru -ArgumentList @(
            '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSScriptRoot\keys.ps1`"", '-App', "`"$exe`"", '-HoldMs', '1000'
        )
        [void]$keys.Handle # Sin esto, PowerShell 5.1 pierde el código de salida.

        $clock = [Diagnostics.Stopwatch]::StartNew()
        $doneAt = $null
        # Un segundo más: después de guardar el historial, la app termina de pegar.
        while (-not $doneAt -or $clock.Elapsed.TotalSeconds -lt $doneAt + 1) {
            $next = $clock.ElapsedMilliseconds + $sampleMs
            $peak = [Math]::Max($peak, (Get-PrivateMb $Root))
            if ($keys.HasExited -and $keys.ExitCode -ne 0) { throw 'No se pudo pulsar el atajo.' }
            if (-not $doneAt -and [IO.File]::GetLastWriteTimeUtc($history) -ne $saved) {
                $doneAt = $clock.Elapsed.TotalSeconds
            }
            if (-not $doneAt -and $clock.Elapsed.TotalSeconds -gt $timeoutSeconds) {
                throw "El dictado $i no llegó al historial."
            }
            Start-Sleep -Milliseconds ([Math]::Max(0, $next - $clock.ElapsedMilliseconds))
        }
    }
    $peak
}

Assert-TestCopy
Initialize-Data
$copy = Start-Process $exe -PassThru
try {
    Write-Output "Midiendo la CPU en reposo. Tarda $($settleSeconds + $idleSeconds) s."
    $cpu = Measure-IdleCpu $copy.Id
    if ($copy.HasExited) { throw 'La copia de prueba se cerró sola.' }

    Write-Output "Midiendo la memoria en $dictations dictados. No uses el teclado ni el ratón."
    # Una segunda copia abre los ajustes y se cierra sola (ADR 0023).
    Start-Process $exe
    Start-Sleep -Seconds 2
    $clipboard = Get-Clipboard -Raw
    try {
        $memory = Measure-DictationMemory $copy.Id
    } finally {
        Set-Clipboard -Value $clipboard
    }
} finally {
    # Cierra también sus procesos de WebView2.
    if (-not $copy.HasExited) { taskkill.exe /PID $copy.Id /T /F | Out-Null }
}

Write-Output ''
Write-Output ('CPU en reposo: {0:N2} % de {1} núcleos (límite: menos de {2} %)' -f $cpu, $cores, $maxCpuPercent)
Write-Output ('Memoria al dictar: {0:N0} MB (límite: {1:N0} MB)' -f $memory, $maxMemoryMb)
if ($cpu -ge $maxCpuPercent -or $memory -gt $maxMemoryMb) {
    [Console]::Error.WriteLine('No cumple RNF-05.')
    exit 1
}
Write-Output 'Cumple RNF-05.'
