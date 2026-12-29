# Day-to-day commands for my_smooth_v2.
#   .\dev.ps1         stop the dev copy, build, start it again beside the Windows taskbar
#   .\dev.ps1 check   formatting, lints and tests
#   .\dev.ps1 stop    stop the dev copy
# The dev copy keeps its data in target\smooth-home, apart from an installed Smooth.
param([ValidateSet('run', 'check', 'stop')][string]$Do = 'run')

$exe = Join-Path $PSScriptRoot 'target\fast\smooth.exe'
$data = Join-Path $PSScriptRoot 'target\smooth-home'
$before = $env:SMOOTH_HOME

function Stop-DevCopy {
    if (Test-Path $exe) { Start-Process $exe '--quit' -Wait }
}

Push-Location $PSScriptRoot
try {
    $env:SMOOTH_HOME = $data
    switch ($Do) {
        'stop' { Stop-DevCopy }
        'check' {
            $failed = @()
            cargo fmt --all --check; if ($LASTEXITCODE) { $failed += 'fmt' }
            cargo clippy --workspace --all-targets; if ($LASTEXITCODE) { $failed += 'clippy' }
            cargo test --workspace; if ($LASTEXITCODE) { $failed += 'test' }
            if ($failed) { Write-Host "FAILED: $($failed -join ', ')" -ForegroundColor Red; exit 1 }
            Write-Host 'All checks passed.' -ForegroundColor Green
        }
        'run' {
            # A running program cannot be overwritten by the linker.
            Stop-DevCopy
            cargo build -p smooth-shell --profile fast
            if ($LASTEXITCODE) { exit 1 }
            if (-not (Test-Path $data)) {
                New-Item -ItemType Directory $data | Out-Null
                # Begin with the settings already in use, such as the typeface.
                $own = Join-Path $env:LOCALAPPDATA 'Smooth\config.toml'
                if (Test-Path $own) { Copy-Item $own $data }
            }
            Start-Process $exe '--try'
            Write-Host "Started $exe --try" -ForegroundColor Green
        }
    }
} finally {
    $env:SMOOTH_HOME = $before
    Pop-Location
}
