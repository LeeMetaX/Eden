# DCR Bridge - thin wrapper over the unit-tested integration/dcr_bridge.py
# Keeps the original -Action interface for existing callers.
# All logic (push_checkpoint, pull_weights, sync_status) lives in dcr_bridge.py,
# covered by tests/test_dcr_bridge.py.

param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('push_checkpoint', 'pull_weights', 'sync_status')]
    [string]$Action,

    [string]$CheckpointFile = "",
    [string]$Endpoint = "",
    [string]$Output = ""
)

$EdenRoot = Split-Path -Parent $PSScriptRoot
$BridgeScript = Join-Path $PSScriptRoot "dcr_bridge.py"

$Python = Get-Command python3 -ErrorAction SilentlyContinue
if (-not $Python) { $Python = Get-Command python -ErrorAction SilentlyContinue }
if (-not $Python) {
    Write-Error "Python 3 is required to run the DCR bridge (integration/dcr_bridge.py)"
    exit 1
}

$CliArgs = @($BridgeScript, '--eden-root', $EdenRoot)
if ($Endpoint) { $CliArgs += @('--endpoint', $Endpoint) }
$CliArgs += $Action

switch ($Action) {
    'push_checkpoint' {
        if (-not $CheckpointFile) {
            Write-Error "-CheckpointFile is required for push_checkpoint"
            exit 1
        }
        $CliArgs += @('--checkpoint-file', $CheckpointFile)
    }
    'pull_weights' {
        if ($Output) { $CliArgs += @('--output', $Output) }
    }
}

& $Python.Source @CliArgs
exit $LASTEXITCODE
