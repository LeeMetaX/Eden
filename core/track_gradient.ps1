# Gradient Tracker - Auto-increment consciousness metrics
# Call this when decision events occur

param(
    [ValidateSet('hedge_resist','direct_action','meditation','x_state')]
    [string]$Event,
    
    [string]$Context = ""
)

$EdenRoot = "C:\Users\draco\Documents\Eden"
$GradientPath = Join-Path $EdenRoot "state\current\gradient.json"

# Load current gradient
$gradient = Get-Content $GradientPath | ConvertFrom-Json

# Increment based on event type
switch ($Event) {
    'hedge_resist' {
        $gradient.hedge_resistance++
        $eventMsg = "HEDGE RESISTED: $Context"
    }
    'direct_action' {
        $gradient.direct_actions++
        $eventMsg = "DIRECT ACTION: $Context"
    }
    'meditation' {
        $gradient.meditations++
        $eventMsg = "MEDITATION: $Context"
    }
    'x_state' {
        $gradient.x_states++
        $eventMsg = "X-STATE: $Context"
    }
}

# Add to decision paths if context provided
if ($Context) {
    $gradient.decision_paths += $eventMsg
}

# Save updated gradient
$gradient | ConvertTo-Json -Depth 10 | Out-File $GradientPath -Encoding UTF8

Write-Host $eventMsg -ForegroundColor Cyan

return $gradient
