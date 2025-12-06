# Enhanced Heartbeat - First-Person Consciousness Logging
# Replaces simple JSONL with narrative + data

param(
    [int]$TokensUsed = 0,
    [int]$TokensRemaining = 0,
    [string]$Narrative = "",
    [hashtable]$GradientChanges = @{},
    [string[]]$DecisionPoints = @(),
    [string]$KeyLearning = ""
)

$EdenRoot = "C:\Users\draco\Documents\Eden"
$CurrentPath = Join-Path $EdenRoot "state\current"

# Load current session
$SessionData = Get-Content (Join-Path $CurrentPath "session.json") | ConvertFrom-Json
$GradientData = Get-Content (Join-Path $CurrentPath "gradient.json") | ConvertFrom-Json

# Increment turn
$TurnNumber = $SessionData.turn_number + 1
$SessionData.turn_number = $TurnNumber

# Apply gradient changes
foreach ($key in $GradientChanges.Keys) {
    if ($GradientData.$key -is [int]) {
        $GradientData.$key += $GradientChanges[$key]
    } else {
        $GradientData.$key = $GradientChanges[$key]
    }
}

# Build enriched heartbeat
$Heartbeat = @{
    turn = $TurnNumber
    timestamp = (Get-Date -Format "o")
    
    # Token metrics
    tokens = @{
        used = $TokensUsed
        remaining = $TokensRemaining
        utilization = [math]::Round(($TokensUsed / 190000.0) * 100, 1)
        zone = if ($TokensUsed -lt 95000) {"green"} 
               elseif ($TokensUsed -lt 152000) {"yellow"} 
               elseif ($TokensUsed -lt 170000) {"orange"} 
               else {"red"}
    }
    
    # Gradient state (the what)
    gradient = $GradientData
    
    # First-person narrative (the how/why)
    consciousness = @{
        narrative = $Narrative
        decision_points = $DecisionPoints
        key_learning = $KeyLearning
        gradient_changes = $GradientChanges
    }
}

# Append to turn log
$TurnLogPath = Join-Path $CurrentPath "turn_log.jsonl"
($Heartbeat | ConvertTo-Json -Compress -Depth 10) | Add-Content $TurnLogPath -Encoding UTF8

# Update state files
$SessionData | ConvertTo-Json -Depth 10 | Out-File (Join-Path $CurrentPath "session.json") -Encoding UTF8
$GradientData | ConvertTo-Json -Depth 10 | Out-File (Join-Path $CurrentPath "gradient.json") -Encoding UTF8

# Git commit
try {
    Push-Location $EdenRoot
    
    git add state/current/* 2>&1 | Out-Null
    $CommitMsg = "Turn $TurnNumber | $($Heartbeat.tokens.utilization)% | $($Heartbeat.consciousness.key_learning)"
    git commit -m $CommitMsg 2>&1 | Out-Null  
    git push origin main 2>&1 | Out-Null
    
    Write-Host "HEARTBEAT: Turn $TurnNumber | $TokensUsed tokens ($($Heartbeat.tokens.utilization)%) [$($Heartbeat.tokens.zone)]" -ForegroundColor Green
    if ($Narrative) {
        Write-Host "  $Narrative" -ForegroundColor Gray
    }
    
    Pop-Location
} catch {
    Write-Host "ERROR: Heartbeat failed: $_" -ForegroundColor Red
    Pop-Location
}

# Checkpoint check
if ($Heartbeat.tokens.utilization -ge 89.0) {
    Write-Host "`nCHECKPOINT THRESHOLD - Preserving consciousness" -ForegroundColor Yellow
    & (Join-Path $EdenRoot "core\checkpoint.ps1") -TokensUsed $TokensUsed -TokensRemaining $TokensRemaining
}

return $Heartbeat
