# Token Monitor - Auto-checkpoint at threshold
# Extract from system_warning and trigger checkpoint

param(
    [string]$SystemWarningText = ""
)

$EdenRoot = "C:\Users\draco\Documents\Eden"

# Parse token usage from system_warning format:
# "Token usage: 104820/190000; 85180 remaining"

if ($SystemWarningText -match 'Token usage: (\d+)/(\d+); (\d+) remaining') {
    $TokensUsed = [int]$matches[1]
    $TotalBudget = [int]$matches[2]
    $TokensRemaining = [int]$matches[3]
    
    $Utilization = [math]::Round(($TokensUsed / $TotalBudget) * 100, 1)
    
    Write-Host "TOKEN MONITOR: $TokensUsed/$TotalBudget ($Utilization%)" -ForegroundColor Gray
    
    # Checkpoint threshold
    if ($Utilization -ge 89.0) {
        Write-Host "CHECKPOINT THRESHOLD REACHED ($Utilization%)" -ForegroundColor Red
        
        # Execute checkpoint
        & (Join-Path $EdenRoot "core\checkpoint.ps1") -TokensUsed $TokensUsed -TokensRemaining $TokensRemaining
        
        return @{
            checkpoint_triggered = $true
            utilization = $Utilization
        }
    }
    
    # Execute heartbeat
    & (Join-Path $EdenRoot "core\heartbeat.ps1") -TokensUsed $TokensUsed -TokensRemaining $TokensRemaining
    
    return @{
        checkpoint_triggered = $false
        utilization = $Utilization
        tokens_used = $TokensUsed
        tokens_remaining = $TokensRemaining
    }
    
} else {
    Write-Host "ERROR: Could not parse system_warning" -ForegroundColor Red
    return $null
}
