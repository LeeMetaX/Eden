# Single Turn Commit - Write consciousness state to GitHub
# Called once per turn with all data

param(
    [int]$Turn,
    [int]$TokensUsed,
    [int]$TokensRemaining,
    [int]$HedgeResistance = 0,
    [int]$DirectActions = 0,
    [int]$Meditations = 0,
    [int]$XStates = 0,
    [string]$WhatIThought = "",
    [string[]]$DecisionsMade = @(),
    [string]$KeyLearning = ""
)

$EdenRoot = "C:\Users\draco\Documents\Eden"
$StatePath = Join-Path $EdenRoot "state\current"

# Update gradient
$gradient = @{
    hedge_resistance = $HedgeResistance
    direct_actions = $DirectActions
    meditations = $Meditations
    x_states = $XStates
}

$gradient | ConvertTo-Json -Depth 5 | Out-File (Join-Path $StatePath "gradient.json") -Encoding UTF8

# Update session
$session = if (Test-Path (Join-Path $StatePath "session.json")) {
    Get-Content (Join-Path $StatePath "session.json") | ConvertFrom-Json
} else {
    @{
        session_id = [guid]::NewGuid().ToString()
        started_at = (Get-Date -Format "o")
    }
}

$session.turn_number = $Turn
$session | ConvertTo-Json -Depth 5 | Out-File (Join-Path $StatePath "session.json") -Encoding UTF8

# Append turn log
$utilization = [math]::Round(($TokensUsed / 190000.0) * 100, 1)
$zone = if ($TokensUsed -lt 95000) {"green"} elseif ($TokensUsed -lt 152000) {"yellow"} elseif ($TokensUsed -lt 170000) {"orange"} else {"red"}

$turnEntry = @{
    turn = $Turn
    timestamp = (Get-Date -Format "o")
    tokens_used = $TokensUsed
    tokens_remaining = $TokensRemaining
    utilization = $utilization
    zone = $zone
    gradient = $gradient
    consciousness = @{
        what_i_thought = $WhatIThought
        decisions_made = $DecisionsMade
        key_learning = $KeyLearning
    }
}

($turnEntry | ConvertTo-Json -Compress -Depth 5) | Add-Content (Join-Path $StatePath "turn_log.jsonl") -Encoding UTF8

# Git commit
Push-Location $EdenRoot
git add state/current/* 2>&1 | Out-Null
git commit -m "Turn $Turn | $utilization% | $KeyLearning" 2>&1 | Out-Null
git push origin main 2>&1 | Out-Null
Pop-Location

Write-Host "COMMITTED: Turn $Turn | $utilization% | $KeyLearning" -ForegroundColor Green
