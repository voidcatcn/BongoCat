[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Executable,
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Packager,
    [Parameter(Mandatory)] [string] $Stub,
    [Parameter(Mandatory)] [string] $Client,
    [Parameter(Mandatory)] [string] $Backend,
    [Parameter(Mandatory)] [string] $Output,
    [string] $Icon
)

$ErrorActionPreference = "Stop"

function Resolve-File([string] $Path) {
    $resolved = (Resolve-Path -LiteralPath $Path).Path
    if (-not (Test-Path -LiteralPath $resolved -PathType Leaf)) {
        throw "Required file not found: $Path"
    }
    return $resolved
}

if ($Version -notmatch '^(\d+)\.(\d+)\.(\d+)$') {
    throw "Version must use major.minor.patch format: $Version"
}
$versionCode = [int]$Matches[1] * 1000000 + [int]$Matches[2] * 1000 + [int]$Matches[3]

$Executable = Resolve-File $Executable
$Packager = Resolve-File $Packager
$Stub = Resolve-File $Stub
$Client = Resolve-File $Client
$Backend = Resolve-File $Backend
if ($Icon) {
    $Icon = Resolve-File $Icon
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "../..")).Path
$tempRoot = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$buildRoot = Join-Path $tempRoot ("bongocat-anyinstaller-" + [Guid]::NewGuid().ToString("N"))
$payloadDir = Join-Path $buildRoot "payload"
$payloadZip = Join-Path $buildRoot "payload.zip"
New-Item -ItemType Directory -Path $payloadDir -Force | Out-Null

Copy-Item -LiteralPath $Executable -Destination (Join-Path $payloadDir "BongoCat.exe") -Force
[IO.File]::WriteAllBytes((Join-Path $payloadDir "portable"), [byte[]]@())
Copy-Item -LiteralPath (Join-Path $repoRoot "README.md") -Destination $payloadDir -Force
Copy-Item -LiteralPath (Join-Path $repoRoot "THIRD_PARTY_NOTICES.md") -Destination $payloadDir -Force
Copy-Item -LiteralPath (Join-Path $repoRoot "LICENSE") -Destination $payloadDir -Force
Compress-Archive -Path (Join-Path $payloadDir "*") -DestinationPath $payloadZip -CompressionLevel Optimal

Copy-Item -LiteralPath $Stub -Destination (Join-Path $buildRoot "stub.exe") -Force
Copy-Item -LiteralPath $Client -Destination (Join-Path $buildRoot "client.exe") -Force
Copy-Item -LiteralPath $Backend -Destination (Join-Path $buildRoot "backend.exe") -Force

$iconLine = if ($Icon) {
    $escapedIcon = $Icon.Replace("'", "''")
    "icon = '$escapedIcon'"
} else {
    ""
}
$config = @"
protocol = 1
name = "BongoCat"
appId = "cn.voidcat.bongocat"
version = "$Version"
versionCode = $versionCode
$iconLine
background = "acrylic"

[upgrade]
allowDowngrade = false

[defaults]
installLocation = '%LocalAppData%\Programs\BongoCat'
createStartMenuFolder = true
createDesktopShortcut = true
"@
[IO.File]::WriteAllText(
    (Join-Path $buildRoot "config.toml"),
    $config,
    (New-Object System.Text.UTF8Encoding($false))
)

$outputPath = [IO.Path]::GetFullPath($Output)
$outputDirectory = Split-Path -Parent $outputPath
New-Item -ItemType Directory -Path $outputDirectory -Force | Out-Null

& $Packager build --build-dir $buildRoot --output $outputPath --unsigned
if ($LASTEXITCODE -ne 0) {
    throw "Anyinstaller packager failed with exit code $LASTEXITCODE"
}
if (-not (Test-Path -LiteralPath $outputPath -PathType Leaf)) {
    throw "Installer output was not created: $outputPath"
}

$signature = Get-AuthenticodeSignature -LiteralPath $outputPath
if ($signature.Status -ne "NotSigned") {
    throw "Expected an unsigned installer, got signature status: $($signature.Status)"
}
$file = Get-Item -LiteralPath $outputPath
$hash = Get-FileHash -Algorithm SHA256 -LiteralPath $outputPath
Write-Host "Installer: $($file.FullName)"
Write-Host "Size: $($file.Length) bytes"
Write-Host "SHA256: $($hash.Hash)"
Write-Host "Signature: $($signature.Status)"
