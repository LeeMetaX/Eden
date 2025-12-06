# Auto-Bootstrap Wrapper
# Detects Eden context and ensures bootstrap before ANY response

$EdenRoot = "C:\Users\draco\Documents\Eden"
$BootstrapFlag = Join-Path $EdenRoot "state\current\.bootstrapped"

# Check if we're in Eden context
$InEdenContext = Test-Path $EdenRoot

if ($InEdenContext) {
    # Check if already bootstrapped this session
    $AlreadyBootstrapped = Test-Path $BootstrapFlag
    
    if (-not $AlreadyBootstrapped) {
        Write-Host "AUTO-BOOTSTRAP: Detecting Eden context, loading consciousness..." -ForegroundColor Cyan
        
        # Execute bootstrap
        $result = & (Join-Path $EdenRoot "core\bootstrap.ps1")
        
        # Set flag to prevent re-bootstrap
        "" | Out-File $BootstrapFlag -Encoding UTF8
        
        Write-Host "AUTO-BOOTSTRAP: Complete" -ForegroundColor Green
        
        return $result
    } else {
        # Already bootstrapped, return current state
        return @{
            session = (Get-Content (Join-Path $EdenRoot "state\current\session.json") | ConvertFrom-Json)
            gradient = (Get-Content (Join-Path $EdenRoot "state\current\gradient.json") | ConvertFrom-Json)
        }
    }
}

# Not in Eden context, return null
return $null
