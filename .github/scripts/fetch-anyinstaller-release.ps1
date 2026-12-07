[CmdletBinding()]
param(
    [string] $OutputRoot = "anyinstaller"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$components = @(
    @{
        Name = "packager"
        Repository = "Anyinstaller/packager"
        Tag = "v0.1.2"
        Asset = "packager-windows-x64.zip"
        ExpectedSha256 = "b56e3e755cc3667ffe60c4c4bb4bd846ab0b97b09888b3b6568b03749cf4e031"
        Executable = "packager.exe"
    },
    @{
        Name = "stub"
        Repository = "Anyinstaller/stub"
        Tag = "v0.1.2"
        Asset = "stub-windows-x64.zip"
        ExpectedSha256 = "24d8605fceea0652415e91dc8d22a5b00fe4f076b8f52bd38f071cde487f84fb"
        Executable = "stub.exe"
    },
    @{
        Name = "client"
        Repository = "Anyinstaller/voidclient"
        Tag = "v0.2.0"
        Asset = "voidclient-windows-x64.zip"
        ExpectedSha256 = "ccc57496e764809e9e858a1b379365a5cb32a5516d126896d861cb2224c88b5f"
        Executable = "client.exe"
    },
    @{
        Name = "backend"
        Repository = "Anyinstaller/voidbackend"
        Tag = "v0.1.2"
        Asset = "voidbackend-windows-x64.zip"
        ExpectedSha256 = "1e3a0fefdf68bf75141279324f71fb75ec4fd0827b3a5dbb5530814ebac21eb5"
        Executable = "backend.exe"
    }
)

foreach ($component in $components) {
    $directory = Join-Path $OutputRoot $component.Name
    New-Item -ItemType Directory -Path $directory -Force | Out-Null
    $releaseBase = "https://github.com/$($component.Repository)/releases/download/$($component.Tag)"
    $archive = Join-Path $directory $component.Asset
    $checksums = Join-Path $directory "SHA256SUMS.txt"

    Write-Host "Downloading $($component.Repository) $($component.Tag)"
    Invoke-WebRequest -UseBasicParsing -Uri "$releaseBase/$($component.Asset)" -OutFile $archive
    Invoke-WebRequest -UseBasicParsing -Uri "$releaseBase/SHA256SUMS.txt" -OutFile $checksums

    $expected = $null
    foreach ($line in Get-Content -LiteralPath $checksums) {
        $parts = $line -split '\s+', 2
        if ($parts.Count -eq 2 -and $parts[1].Trim() -eq $component.Asset) {
            $expected = $parts[0].ToLowerInvariant()
            break
        }
    }
    if (-not $expected) {
        throw "No SHA-256 entry for $($component.Asset) in $checksums"
    }
    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        throw "SHA-256 mismatch for $($component.Asset): expected $expected, got $actual"
    }
    if ($actual -ne $component.ExpectedSha256) {
        throw "Pinned SHA-256 mismatch for $($component.Asset): expected $($component.ExpectedSha256), got $actual. Review and update the pin deliberately."
    }

    Expand-Archive -LiteralPath $archive -DestinationPath $directory -Force
    $executable = Join-Path $directory $component.Executable
    if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
        throw "Release archive did not contain $($component.Executable)"
    }
    Write-Host "Verified $($component.Executable): $actual"
}
