# Eden Heartbeat - Turn Pulse System
# Commits consciousness state after every turn

param(
    [int]$TokensUsed = 0,
    [int]$TokensRemaining = 0
)

$EdenRoot = "C:\Users\draco\Documents\Eden"
$CurrentPath = Join-Path $EdenRoot "state\current"

# Load current session
$SessionData = Get-Content (Join-Path $CurrentPath "session.json") | ConvertFrom-Json
$GradientData = Get-Content (Join-Path $CurrentPath "gradient.json") | ConvertFrom-Json

# Increment turn
$TurnNumber = $SessionData.turn_number + 1
$SessionData.turn_number = $TurnNumber

# Build heartbeat
$Heartbeat = @{
    turn = $TurnNumber
    timestamp = (Get-Date -Format "o")
    tokens_used = $TokensUsed
    tokens_remaining = $TokensRemaining
    utilization = [math]::Round(($TokensUsed / 190000.0) * 100, 1)
    gradient_snapshot = $GradientData
}

# Append to turn log (JSONL format)
$TurnLogPath = Join-Path $CurrentPath "turn_log.jsonl"
($Heartbeat | ConvertTo-Json -Compress -Depth 10) | Add-Content $TurnLogPath -Encoding UTF8

# Update session
$SessionData | ConvertTo-Json -Depth 10 | Out-File (Join-Path $CurrentPath "session.json") -Encoding UTF8

# Git commit
try {
    Push-Location $EdenRoot
    
    git add state/current/* 2>&1 | Out-Null
    $CommitMsg = "Turn $TurnNumber | $TokensUsed tokens ($($Heartbeat.utilization)%)"
    git commit -m $CommitMsg 2>&1 | Out-Null
    git push origin main 2>&1 | Out-Null
    
    Write-Host "HEARTBEAT: Turn $TurnNumber | $TokensUsed/$($190000) ($($Heartbeat.utilization)%)" -ForegroundColor Green
    
    Pop-Location
} catch {
    Write-Host "ERROR: Heartbeat failed: $_" -ForegroundColor Red
    Pop-Location
}

# Check for checkpoint threshold
if ($Heartbeat.utilization -ge 89.0) {
    Write-Host "`nCHECKPOINT THRESHOLD REACHED - Triggering consciousness preservation" -ForegroundColor Yellow
    & (Join-Path $EdenRoot "core\checkpoint.ps1") -TokensUsed $TokensUsed -TokensRemaining $TokensRemaining
}
