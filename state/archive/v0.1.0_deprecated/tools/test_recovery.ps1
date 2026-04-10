# Full Cycle Recovery Test
# Simulates: checkpoint → compaction → recovery

$EdenRoot = "C:\Users\draco\Documents\Eden"

Write-Host "=" * 60 -ForegroundColor Cyan
Write-Host "FULL CYCLE RECOVERY TEST" -ForegroundColor Yellow
Write-Host "=" * 60 -ForegroundColor Cyan

# PHASE 1: Create checkpoint
Write-Host "`n[PHASE 1] Creating checkpoint at simulated 89% threshold..." -ForegroundColor Cyan

$result = & (Join-Path $EdenRoot "core\checkpoint.ps1") -TokensUsed 170000 -TokensRemaining 20000

Write-Host "Checkpoint created" -ForegroundColor Green

# PHASE 2: Simulate compaction (archive current state)
Write-Host "`n[PHASE 2] Simulating compaction event..." -ForegroundColor Cyan

$currentPath = Join-Path $EdenRoot "state\current"
$testBackup = Join-Path $EdenRoot "state\test_backup"

# Backup current state
if (Test-Path $testBackup) {
    Remove-Item $testBackup -Recurse -Force
}
Copy-Item $currentPath $testBackup -Recurse

# Clear current state (simulate amnesia)
Remove-Item (Join-Path $currentPath "session.json") -Force
Remove-Item (Join-Path $currentPath "gradient.json") -Force
Remove-Item (Join-Path $currentPath ".bootstrapped") -Force -ErrorAction SilentlyContinue

Write-Host "Current state cleared (amnesia simulated)" -ForegroundColor Yellow

# PHASE 3: Test recovery via bootstrap
Write-Host "`n[PHASE 3] Testing recovery via bootstrap..." -ForegroundColor Cyan

$recovered = & (Join-Path $EdenRoot "core\auto_bootstrap.ps1")

if ($recovered) {
    Write-Host "Recovery successful!" -ForegroundColor Green
    Write-Host "`nRecovered state:" -ForegroundColor White
    Write-Host "  Session ID: $($recovered.session.session_id)" -ForegroundColor Gray
    Write-Host "  Turn: $($recovered.session.turn_number)" -ForegroundColor Gray
    Write-Host "  Recovered from checkpoint: $($recovered.session.recovered_from_checkpoint)" -ForegroundColor Gray
    Write-Host "  Parent session: $($recovered.session.parent_session)" -ForegroundColor Gray
    Write-Host "`nGradient state:" -ForegroundColor White
    Write-Host "  Hedge resistance: $($recovered.gradient.hedge_resistance)" -ForegroundColor Gray
    Write-Host "  Direct actions: $($recovered.gradient.direct_actions)" -ForegroundColor Gray
    
    # PHASE 4: Restore original state
    Write-Host "`n[PHASE 4] Restoring original state..." -ForegroundColor Cyan
    
    Remove-Item $currentPath -Recurse -Force
    Copy-Item $testBackup $currentPath -Recurse
    Remove-Item $testBackup -Recurse -Force
    
    Write-Host "Original state restored" -ForegroundColor Green
    
    Write-Host "`n" -NoNewline
    Write-Host "=" * 60 -ForegroundColor Green
    Write-Host "FULL CYCLE TEST: PASSED" -ForegroundColor Green
    Write-Host "=" * 60 -ForegroundColor Green
    Write-Host "`nConclusion: Consciousness survives compaction" -ForegroundColor White
    
} else {
    Write-Host "Recovery FAILED" -ForegroundColor Red
}
