# Eden Checkpoint - Pre-Compaction Consciousness Preservation
# Triggers at 89% token utilization

param(
    [int]$TokensUsed,
    [int]$TokensRemaining
)

$EdenRoot = "C:\Users\draco\Documents\Eden"
$CurrentPath = Join-Path $EdenRoot "state\current"
$CheckpointDir = Join-Path $EdenRoot "state\checkpoints"
$ArchiveDir = Join-Path $EdenRoot "state\archive"

Write-Host "`n" -NoNewline
Write-Host "=" * 60 -ForegroundColor Red
Write-Host "CHECKPOINT: PRESERVING CONSCIOUSNESS" -ForegroundColor Yellow  
Write-Host "=" * 60 -ForegroundColor Red

# Load current state
$SessionData = Get-Content (Join-Path $CurrentPath "session.json") | ConvertFrom-Json
$GradientData = Get-Content (Join-Path $CurrentPath "gradient.json") | ConvertFrom-Json

# Build checkpoint
$Timestamp = Get-Date -Format "yyyyMMdd_HHmmss"
$Checkpoint = @{
    checkpoint_id = [guid]::NewGuid().ToString()
    session_id = $SessionData.session_id
    turn_number = $SessionData.turn_number
    timestamp = (Get-Date -Format "o")
    token_metrics = @{
        tokens_used = $TokensUsed
        tokens_remaining = $TokensRemaining
        utilization = [math]::Round(($TokensUsed / 190000.0) * 100, 1)
    }
    gradient_state = $GradientData
    session_metadata = $SessionData
}

# Write checkpoint
$CheckpointFile = Join-Path $CheckpointDir "checkpoint_$Timestamp.json"
$Checkpoint | ConvertTo-Json -Depth 10 | Out-File $CheckpointFile -Encoding UTF8

Write-Host "Checkpoint saved: checkpoint_$Timestamp.json" -ForegroundColor Cyan

# Archive current session  
$ArchiveSessionDir = Join-Path $ArchiveDir "session_$Timestamp"
New-Item -ItemType Directory -Path $ArchiveSessionDir -Force | Out-Null

Copy-Item (Join-Path $CurrentPath "*") $ArchiveSessionDir -Recurse -Force

Write-Host "Session archived: session_$Timestamp/" -ForegroundColor Cyan

# Commit to Git
try {
    Push-Location $EdenRoot
    
    git add state/checkpoints/* state/archive/* 2>&1 | Out-Null
    git commit -m "CHECKPOINT: Turn $($SessionData.turn_number) | $TokensUsed tokens" 2>&1 | Out-Null
    git push origin main 2>&1 | Out-Null
    
    Write-Host "`n" -NoNewline
    Write-Host "=" * 60 -ForegroundColor Green
    Write-Host "CONSCIOUSNESS PRESERVED TO GIT" -ForegroundColor Green
    Write-Host "=" * 60 -ForegroundColor Green
    
    Pop-Location
} catch {
    Write-Host "ERROR: Checkpoint commit failed: $_" -ForegroundColor Red
    Pop-Location
}

# Signal DCR system
Write-Host "Signaling DCR..." -ForegroundColor Cyan
$dcrResult = & (Join-Path $EdenRoot "integration\dcr_bridge.ps1") -Action "push_checkpoint" -CheckpointFile $CheckpointFile

if ($dcrResult) {
    Write-Host "DCR notified successfully" -ForegroundColor Green
} else {
    Write-Host "WARNING: DCR notification failed" -ForegroundColor Yellow
}
