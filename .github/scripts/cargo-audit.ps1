[CmdletBinding()]
param(
    [string] $Lockfile = "Cargo.lock",
    [string] $Config = "audit.toml"
)

$ErrorActionPreference = "Stop"

$ignores = Select-String -LiteralPath $Config -Pattern '"(RUSTSEC-\d{4}-\d{4})"' |
    ForEach-Object { $_.Matches[0].Groups[1].Value }
$arguments = @("audit", "--file", $Lockfile)
foreach ($id in $ignores) {
    $arguments += @("--ignore", $id)
}

& cargo @arguments
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}
