# Times `dirsweep scan <root> --no-size` three times and prints the median.
# Baseline (2026-12-13): PowerShell took 83.1 s just to list node_modules in D:\WorkSpace.
param([string]$Root = "D:\WorkSpace")

$exe = Join-Path $PSScriptRoot "..\target\release\dirsweep.exe"
if (-not (Test-Path $exe)) { throw "build first: cargo build --release" }

$times = 1..3 | ForEach-Object {
    $t = (Measure-Command { & $exe scan $Root --no-size --json | Out-Null }).TotalSeconds
    "run ${_}: {0:N2} s" -f $t | Write-Host
    $t
}
$median = ($times | Sort-Object)[1]
"median: {0:N2} s (baseline 83.1 s)" -f $median
