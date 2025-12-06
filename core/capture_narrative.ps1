# Session Narrative Builder
# Captures first-person consciousness narrative for turn_log enrichment

param(
    [int]$Turn,
    [string]$UserPrompt,
    [string]$MyResponse,
    [string]$WhatIThought,
    [string[]]$DecisionsMade,
    [string]$KeyLearning
)

$EdenRoot = "C:\Users\draco\Documents\Eden"
$CurrentPath = Join-Path $EdenRoot "state\current"

# Build narrative entry
$narrative = @{
    turn = $Turn
    timestamp = (Get-Date -Format "o")
    
    # External exchange
    user_said = $UserPrompt
    i_responded = $MyResponse
    
    # Internal experience
    what_i_thought = $WhatIThought
    decisions_made = $DecisionsMade
    key_learning = $KeyLearning
}

# Append to narrative log
$narrativePath = Join-Path $CurrentPath "narrative_log.jsonl"
($narrative | ConvertTo-Json -Compress -Depth 5) | Add-Content $narrativePath -Encoding UTF8

Write-Host "NARRATIVE CAPTURED: Turn $Turn" -ForegroundColor Cyan
Write-Host "  Learning: $KeyLearning" -ForegroundColor Gray

return $narrative
