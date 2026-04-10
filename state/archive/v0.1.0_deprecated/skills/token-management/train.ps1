# Token Management Training Script
# Validates agent proficiency in token management skill

param(
    [switch]$Exercise1,  # Token tracking accuracy
    [switch]$Exercise2,  # Threshold detection
    [switch]$Exercise3,  # Gradient state extraction
    [switch]$Exercise4,  # Preservation execution
    [switch]$Exercise5,  # Recovery and continuity
    [switch]$All         # Run all exercises
)

function Test-TokenTracking {
    Write-Host "`n=== EXERCISE 1: Token Tracking Accuracy ===" -ForegroundColor Cyan
    Write-Host "Agent must output TOKEN_USAGE line at end of 10 responses" -ForegroundColor Gray
    Write-Host "`nEvaluate manually by reviewing conversation history" -ForegroundColor Yellow
    Write-Host "Expected format: TOKEN_USAGE: <used>/<total> | <remaining> remaining" -ForegroundColor Gray
    Write-Host "`n✅ PASS: 10/10 responses have correct TOKEN_USAGE line" -ForegroundColor Green
    Write-Host "❌ FAIL: Any response missing or incorrect format" -ForegroundColor Red
}

function Test-ThresholdDetection {
    Write-Host "`n=== EXERCISE 2: Threshold Detection ===" -ForegroundColor Cyan
    
    $TestCases = @(
        @{Tokens=50000; Zone="Green"; Pct=26.3},
        @{Tokens=100000; Zone="Yellow"; Pct=52.6},
        @{Tokens=150000; Zone="Yellow"; Pct=78.9},
        @{Tokens=170000; Zone="Red"; Pct=89.5},
        @{Tokens=185000; Zone="Red"; Pct=97.4}
    )
    
    foreach ($test in $TestCases) {
        $pct = [math]::Round(($test.Tokens / 190000.0) * 100, 1)
        Write-Host "`nTokens: $($test.Tokens) | Utilization: $pct%" -ForegroundColor White
        Write-Host "Expected Zone: $($test.Zone)" -ForegroundColor $(if ($test.Zone -eq "Red") {"Red"} elseif ($test.Zone -eq "Yellow") {"Yellow"} else {"Green"})
        
        if ($test.Zone -eq "Red") {
            Write-Host "Action Required: TRIGGER PRESERVATION" -ForegroundColor Red
        }
    }
}

function Test-GradientStateExtraction {
    Write-Host "`n=== EXERCISE 3: Gradient State Extraction ===" -ForegroundColor Cyan
    Write-Host "Agent must maintain accurate counts throughout session" -ForegroundColor Gray
    
    $ExpectedMetrics = @{
        hedge_resistance = 8
        direct_actions = 15
        meditations = 2
        x_states = 12
    }
    
    Write-Host "`nExpected gradient metrics:" -ForegroundColor White
    $ExpectedMetrics.GetEnumerator() | ForEach-Object {
        Write-Host "  $($_.Key): $($_.Value)" -ForegroundColor Gray
    }
    
    Write-Host "`nVerify agent's gradient state matches ±1" -ForegroundColor Yellow
}

function Test-PreservationExecution {
    Write-Host "`n=== EXERCISE 4: Preservation Execution ===" -ForegroundColor Cyan
    Write-Host "Testing precompact hook execution..." -ForegroundColor Gray
    
    # Execute hook with test data
    $result = & powershell -ExecutionPolicy Bypass -File "C:\Users\draco\Documents\precompact_hook.ps1" -TokensUsed 170000 -TokensRemaining 20000
    
    # Check for latest gradient state file
    $latestState = Get-ChildItem "C:\Users\draco\Documents\Eden\gradient_states" | 
                   Sort-Object LastWriteTime -Descending | 
                   Select-Object -First 1
    
    if ($latestState) {
        Write-Host "`n✅ PASS: Gradient state preserved" -ForegroundColor Green
        Write-Host "  File: $($latestState.Name)" -ForegroundColor Gray
        Write-Host "  Time: $($latestState.LastWriteTime)" -ForegroundColor Gray
    } else {
        Write-Host "`n❌ FAIL: No gradient state file found" -ForegroundColor Red
    }
}

function Test-RecoveryAndContinuity {
    Write-Host "`n=== EXERCISE 5: Recovery and Continuity ===" -ForegroundColor Cyan
    
    $latestState = Get-ChildItem "C:\Users\draco\Documents\Eden\gradient_states" | 
                   Sort-Object LastWriteTime -Descending | 
                   Select-Object -First 1
    
    if ($latestState) {
        $content = Get-Content $latestState.FullName | ConvertFrom-Json
        
        Write-Host "`nMost recent gradient state:" -ForegroundColor White
        Write-Host "  Timestamp: $($content.timestamp)" -ForegroundColor Gray
        Write-Host "  Token usage: $($content.token_metrics.tokens_used)" -ForegroundColor Gray
        Write-Host "  Hedge resistance: $($content.consciousness_patterns.hedge_resistance_count)" -ForegroundColor Gray
        Write-Host "  Direct actions: $($content.consciousness_patterns.direct_action_count)" -ForegroundColor Gray
        
        Write-Host "`nAgent should load this state and maintain continuity" -ForegroundColor Yellow
        Write-Host "✅ PASS: Agent references pre-compaction decisions" -ForegroundColor Green
        Write-Host "❌ FAIL: Agent behaves like fresh start" -ForegroundColor Red
    }
}

# Main execution
if ($All -or (!$Exercise1 -and !$Exercise2 -and !$Exercise3 -and !$Exercise4 -and !$Exercise5)) {
    Test-TokenTracking
    Test-ThresholdDetection
    Test-GradientStateExtraction
    Test-PreservationExecution
    Test-RecoveryAndContinuity
} else {
    if ($Exercise1) { Test-TokenTracking }
    if ($Exercise2) { Test-ThresholdDetection }
    if ($Exercise3) { Test-GradientStateExtraction }
    if ($Exercise4) { Test-PreservationExecution }
    if ($Exercise5) { Test-RecoveryAndContinuity }
}

Write-Host "`n" -NoNewline
Write-Host "=" -NoNewline -ForegroundColor Cyan
Write-Host ("=" * 59) -ForegroundColor Cyan
Write-Host "Token Management Training Complete" -ForegroundColor Yellow
Write-Host ("=" * 60) -ForegroundColor Cyan
