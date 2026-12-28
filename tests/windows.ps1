param([string]$BinDir = "target/release")
$ErrorActionPreference = "Stop"
$version = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
$testDir = Join-Path ([IO.Path]::GetTempPath()) ("ReelFetch test " + [char]0x2605 + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $testDir | Out-Null
try {
    foreach ($name in "ReelFetch-gui","ReelFetch-terminal") {
        $file = Get-Item (Join-Path $BinDir "$name.exe")
        if ($file.VersionInfo.ProductVersion -ne $version -or $file.VersionInfo.ProductName -ne $name) {
            throw "Invalid Windows resources for $name"
        }
        Copy-Item $file.FullName $testDir
    }
    $helpText = & (Join-Path $testDir 'ReelFetch-terminal.exe') --private --help
    if ($LASTEXITCODE -ne 0 -or ($helpText -join ' ') -notmatch 'ReelFetch-terminal') {
        throw 'Terminal help failed'
    }
    if (Test-Path (Join-Path $testDir 'data/jobs.json')) { throw 'Private help saved preferences' }
    Write-Host "Windows resource and private launch checks passed ($version)"
} finally {
    Remove-Item -LiteralPath $testDir -Recurse -Force
}
