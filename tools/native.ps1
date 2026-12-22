# Permit non-standard Windows Kits installations available on PATH.
param([Parameter(ValueFromRemainingArguments)] [string[]] $CargoArgs)
$ErrorActionPreference = 'Stop'
$oldFxc = $env:GPUI_FXC_PATH
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if (!$env:GPUI_FXC_PATH) {
        $fxc = Get-Command fxc.exe -ErrorAction SilentlyContinue
        if ($fxc) { $env:GPUI_FXC_PATH = $fxc.Source }
    }
    if (!$CargoArgs) { $CargoArgs = @('run') }
    cargo @CargoArgs
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally {
    Pop-Location
    $env:GPUI_FXC_PATH = $oldFxc
}
