# plays a match twice and compares the transcript digests; without arguments,
# replays the demonstration match and also checks agents/demo-match.sha256
param(
    [string] $First = 'agents/idler.pbc',
    [string] $Second = 'agents/harvester.pbc'
)
Set-Location -ErrorAction Stop (Join-Path $PSScriptRoot '..')

function Get-Digest {
    $output = & cargo run --locked --quiet -- match $First $Second
    if ($LASTEXITCODE -ne 0) {
        [Console]::Error.WriteLine("replay: palestre match $First $Second failed, stopping")
        exit 1
    }
    $output | Select-Object -Last 1
}

$one = Get-Digest
$two = Get-Digest
if ($one -ne $two) {
    [Console]::Error.WriteLine("replay: the two runs differ`n  $one`n  $two")
    exit 1
}
if ($PSBoundParameters.Count -eq 0) {
    $expected = 'transcript sha256: ' + (Get-Content -TotalCount 1 agents/demo-match.sha256).Trim()
    if ($one -ne $expected) {
        [Console]::Error.WriteLine("replay: digest differs from agents/demo-match.sha256`n  got      $one`n  expected $expected")
        exit 1
    }
}
Write-Host "replay: ok, $one"
