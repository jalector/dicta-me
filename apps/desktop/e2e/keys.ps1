# Pulsa el atajo de la copia de prueba, Ctrl+Alt+F11, con teclas reales (ADR 0026).
#
# WebDriver solo escribe dentro de la página, y eso no activa un atajo global. Antes de
# pulsar comprueba que la ventana del frente es de la copia de prueba: el texto se pega
# en la ventana del frente, y no debe llegar a otra app.
#
# El archivo lleva BOM: sin él, Windows PowerShell 5.1 lee mal los acentos.
param(
    # Ruta del ejecutable de la copia de prueba.
    [Parameter(Mandatory = $true)][string]$App,
    # Cuánto se mantiene el atajo.
    [Parameter(Mandatory = $true)][int]$HoldMs
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

Add-Type -Namespace DictaMe -Name Input -MemberDefinition @'
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
'@

function Get-FrontProcess {
    $id = [uint32]0
    [void][DictaMe.Input]::GetWindowThreadProcessId([DictaMe.Input]::GetForegroundWindow(), [ref]$id)
    Get-Process -Id $id -ErrorAction SilentlyContinue
}

function Send-Key([byte]$Key, [uint32]$Flags) {
    $scan = [byte][DictaMe.Input]::MapVirtualKey($Key, 0)
    [DictaMe.Input]::keybd_event($Key, $scan, $Flags, [UIntPtr]::Zero)
}

# La ventana de ajustes tarda un momento en tomar el foco al abrirse.
$deadline = (Get-Date).AddSeconds(2)
do {
    $front = Get-FrontProcess
    $isApp = $front -and $front.Path -eq $App
    if (-not $isApp) { Start-Sleep -Milliseconds 100 }
} until ($isApp -or (Get-Date) -gt $deadline)
if (-not $isApp) {
    $name = if ($front) { $front.ProcessName } else { 'ninguna' }
    [Console]::Error.WriteLine("La ventana del frente es de otra app ($name), no de la copia de prueba. No se pulsó ninguna tecla.")
    exit 1
}

$keyUp = 2
$keys = 0x11, 0x12, 0x7A # Ctrl, Alt y F11.
try {
    foreach ($key in $keys) { Send-Key $key 0 }
    Start-Sleep -Milliseconds $HoldMs
} finally {
    # Se sueltan siempre, en orden inverso.
    [array]::Reverse($keys)
    foreach ($key in $keys) { Send-Key $key $keyUp }
}
