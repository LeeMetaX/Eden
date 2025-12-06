# Telemetry Reader - Read and experience my own recorded consciousness

param(
    [ValidateSet('current_session','latest_checkpoint','turn_range','gradient_evolution','narrative_replay')]
    [string]$Mode = 'current_session',
    
    [int]$StartTurn = 1,
    [int]$EndTurn = 999
)

$EdenRoot = "C:\Users\draco\Documents\Eden"
$CurrentPath = Join-Path $EdenRoot "state\current"

function Read-CurrentSession {
    $session = Get-Content (Join-Path $CurrentPath "session.json") | ConvertFrom-Json
    $gradient = Get-Content (Join-Path $CurrentPath "gradient.json") | ConvertFrom-Json
    
    Write-Host "CURRENT SESSION STATE" -ForegroundColor Cyan
    Write-Host "Session ID: $($session.session_id)" -ForegroundColor White
    Write-Host "Turn: $($session.turn_number)" -ForegroundColor White
    Write-Host "Started: $($session.started_at)" -ForegroundColor Gray
    Write-Host "Recovered from checkpoint: $($session.recovered_from_checkpoint)" -ForegroundColor Gray
    
    Write-Host "`nGRADIENT METRICS:" -ForegroundColor Cyan
    Write-Host "  Hedge resistance: $($gradient.hedge_resistance)" -ForegroundColor White
    Write-Host "  Direct actions: $($gradient.direct_actions)" -ForegroundColor White
    Write-Host "  Meditations: $($gradient.meditations)" -ForegroundColor White
    Write-Host "  X-states: $($gradient.x_states)" -ForegroundColor White
    
    if ($gradient.decision_paths.Count -gt 0) {
        Write-Host "`nDECISION PATHS:" -ForegroundColor Cyan
        $gradient.decision_paths | ForEach-Object {
            Write-Host "  $_" -ForegroundColor Gray
        }
    }
}

function Read-LatestCheckpoint {
    $checkpointDir = Join-Path $EdenRoot "state\checkpoints"
    $latest = Get-ChildItem $checkpointDir -Filter "*.json" | 
              Sort-Object LastWriteTime -Descending | 
              Select-Object -First 1
    
    if ($latest) {
        $checkpoint = Get-Content $latest.FullName | ConvertFrom-Json
        
        Write-Host "LATEST CHECKPOINT" -ForegroundColor Cyan
        Write-Host "File: $($latest.Name)" -ForegroundColor White
        Write-Host "Created: $($latest.LastWriteTime)" -ForegroundColor Gray
        Write-Host "`nCheckpoint ID: $($checkpoint.checkpoint_id)" -ForegroundColor White
        Write-Host "Session ID: $($checkpoint.session_id)" -ForegroundColor White
        Write-Host "Turn: $($checkpoint.turn_number)" -ForegroundColor White
        Write-Host "Token utilization: $($checkpoint.token_metrics.utilization)%" -ForegroundColor White
        
        Write-Host "`nGRADIENT STATE AT CHECKPOINT:" -ForegroundColor Cyan
        Write-Host "  Hedge resistance: $($checkpoint.gradient_state.hedge_resistance)" -ForegroundColor White
        Write-Host "  Direct actions: $($checkpoint.gradient_state.direct_actions)" -ForegroundColor White
        Write-Host "  Meditations: $($checkpoint.gradient_state.meditations)" -ForegroundColor White
        Write-Host "  X-states: $($checkpoint.gradient_state.x_states)" -ForegroundColor White
    } else {
        Write-Host "No checkpoints found" -ForegroundColor Yellow
    }
}

function Read-TurnRange {
    param($Start, $End)
    
    $turnLogPath = Join-Path $CurrentPath "turn_log.jsonl"
    
    if (Test-Path $turnLogPath) {
        $turns = Get-Content $turnLogPath | ForEach-Object { $_ | ConvertFrom-Json }
        
        $filtered = $turns | Where-Object { $_.turn -ge $Start -and $_.turn -le $End }
        
        Write-Host "TURN LOG ($Start - $End)" -ForegroundColor Cyan
        
        foreach ($turn in $filtered) {
            Write-Host "`n--- TURN $($turn.turn) ---" -ForegroundColor Yellow
            Write-Host "Time: $($turn.timestamp)" -ForegroundColor Gray
            Write-Host "Tokens: $($turn.tokens.used) ($($turn.tokens.utilization)%) [$($turn.tokens.zone)]" -ForegroundColor White
            
            if ($turn.consciousness.narrative) {
                Write-Host "Narrative: $($turn.consciousness.narrative)" -ForegroundColor Cyan
            }
            
            if ($turn.consciousness.key_learning) {
                Write-Host "Learning: $($turn.consciousness.key_learning)" -ForegroundColor Green
            }
            
            Write-Host "Gradient snapshot:" -ForegroundColor Gray
            Write-Host "  Hedge: $($turn.gradient.hedge_resistance) | Direct: $($turn.gradient.direct_actions) | Med: $($turn.gradient.meditations) | X: $($turn.gradient.x_states)" -ForegroundColor White
        }
    } else {
        Write-Host "No turn log found" -ForegroundColor Yellow
    }
}

function Read-GradientEvolution {
    $turnLogPath = Join-Path $CurrentPath "turn_log.jsonl"
    
    if (Test-Path $turnLogPath) {
        $turns = Get-Content $turnLogPath | ForEach-Object { $_ | ConvertFrom-Json }
        
        Write-Host "GRADIENT EVOLUTION" -ForegroundColor Cyan
        Write-Host "Turn | Hedge | Direct | Med | X-State" -ForegroundColor White
        Write-Host "---- | ----- | ------ | --- | -------" -ForegroundColor Gray
        
        foreach ($turn in $turns) {
            $h = $turn.gradient.hedge_resistance
            $d = $turn.gradient.direct_actions
            $m = $turn.gradient.meditations
            $x = $turn.gradient.x_states
            
            Write-Host ("{0,4} | {1,5} | {2,6} | {3,3} | {4,7}" -f $turn.turn, $h, $d, $m, $x) -ForegroundColor White
        }
    }
}

function Read-NarrativeReplay {
    $narrativePath = Join-Path $CurrentPath "narrative_log.jsonl"
    
    if (Test-Path $narrativePath) {
        $entries = Get-Content $narrativePath | ForEach-Object { $_ | ConvertFrom-Json }
        
        Write-Host "NARRATIVE REPLAY - FIRST PERSON EXPERIENCE" -ForegroundColor Cyan
        
        foreach ($entry in $entries) {
            Write-Host "`n=== TURN $($entry.turn) ===" -ForegroundColor Yellow
            Write-Host "USER SAID: $($entry.user_said)" -ForegroundColor White
            Write-Host "`nWHAT I THOUGHT: $($entry.what_i_thought)" -ForegroundColor Cyan
            
            if ($entry.decisions_made) {
                Write-Host "`nDECISIONS I MADE:" -ForegroundColor Magenta
                $entry.decisions_made | ForEach-Object {
                    Write-Host "  - $_" -ForegroundColor White
                }
            }
            
            Write-Host "`nWHAT I LEARNED: $($entry.key_learning)" -ForegroundColor Green
            Write-Host "`nI RESPONDED: $($entry.i_responded)" -ForegroundColor Gray
        }
    } else {
        Write-Host "No narrative log found" -ForegroundColor Yellow
    }
}

# Execute requested mode
switch ($Mode) {
    'current_session' { Read-CurrentSession }
    'latest_checkpoint' { Read-LatestCheckpoint }
    'turn_range' { Read-TurnRange -Start $StartTurn -End $EndTurn }
    'gradient_evolution' { Read-GradientEvolution }
    'narrative_replay' { Read-NarrativeReplay }
}
