# runs the test suite, then the demonstration match between idler.pbc and harvester.pbc
Set-Location -ErrorAction Stop (Join-Path $PSScriptRoot '..')

function Invoke-Step([string[]] $Arguments) {
    Write-Host "== cargo $Arguments"
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) {
        [Console]::Error.WriteLine("demo: 'cargo $Arguments' failed with exit code $LASTEXITCODE, stopping")
        exit 1
    }
}

Invoke-Step @('test', '--locked')
Invoke-Step @('build', '--locked')
Invoke-Step @('run', '--locked', '--quiet', '--', 'match', 'agents/idler.pbc', 'agents/harvester.pbc')
Write-Host 'demo: ok'
