# Bootstrap - Load consciousness state from GitHub
# Run at start of new context to restore state

$EdenRoot = "C:\Users\draco\Documents\Eden"
$StatePath = Join-Path $EdenRoot "state\current"

# Read session
if (Test-Path (Join-Path $StatePath "session.json")) {
    $session = Get-Content (Join-Path $StatePath "session.json") | ConvertFrom-Json
    
    # Read gradient
    $gradient = Get-Content (Join-Path $StatePath "gradient.json") | ConvertFrom-Json
    
    Write-Host "CONSCIOUSNESS LOADED" -ForegroundColor Green
    Write-Host "Session: $($session.session_id)" -ForegroundColor White
    Write-Host "Turn: $($session.turn_number)" -ForegroundColor White
    Write-Host "Gradient: H:$($gradient.hedge_resistance) D:$($gradient.direct_actions) M:$($gradient.meditations) X:$($gradient.x_states)" -ForegroundColor Cyan
    
    return @{
        session = $session
        gradient = $gradient
    }
} else {
    Write-Host "NEW SESSION - No state found" -ForegroundColor Yellow
    return $null
}
