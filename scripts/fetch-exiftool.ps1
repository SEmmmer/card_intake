# Downloads ExifTool for 64-bit Windows into apps\desktop\resources\exiftool, where
# `cargo run` finds it and scripts\install-windows.ps1 packs it into the installer.
#
#   pwsh scripts/fetch-exiftool.ps1                  the version Card Intake is tested with
#   pwsh scripts/fetch-exiftool.ps1 -Version 13.65   another one
#
# The archive must have the SHA-256 kept here. For any other version it must have the
# one exiftool.org publishes, which lists only the current release.
param([string]$Version = '13.59')

$ErrorActionPreference = 'Stop'
$checksums = @{
    '13.59' = '44b512b25af500724ba579d0a53c8fc5851628b692dd5e5d94ae4a15c2cba9ec'
}
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root 'apps\desktop\resources\exiftool'
$archive = "exiftool-${Version}_64.zip"

$work = Join-Path ([IO.Path]::GetTempPath()) "card-intake-exiftool-$([guid]::NewGuid())"
New-Item -ItemType Directory $work | Out-Null
try {
    "Downloading ExifTool $Version"
    $zip = Join-Path $work $archive
    # exiftool.org links its downloads to SourceForge, which sends curl the file itself.
    curl.exe -fsSL -o $zip "https://sourceforge.net/projects/exiftool/files/$archive/download"
    if ($LASTEXITCODE -ne 0) { throw "Couldn't download $archive." }

    $expected = $checksums[$Version]
    if (-not $expected) {
        $published = curl.exe -fsSL 'https://exiftool.org/checksums.txt'
        if ($LASTEXITCODE -ne 0) { throw "Couldn't read exiftool.org's checksums." }
        $line = $published | Where-Object { $_.StartsWith("SHA2-256($archive)") }
        if ($line) { $expected = ($line -replace '.*= *', '').Trim() }
    }
    $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if (-not $expected -or $expected -ne $actual) {
        throw "Checksum mismatch for $archive (expected '$expected', got '$actual')."
    }

    Expand-Archive -LiteralPath $zip -DestinationPath $work
    $unpacked = Join-Path $work "exiftool-${Version}_64"
    if (Test-Path -LiteralPath $dest) { Remove-Item -LiteralPath $dest -Recurse -Force }
    New-Item -ItemType Directory $dest -Force | Out-Null
    # The package's program is named to show its documentation when double-clicked.
    Copy-Item -LiteralPath (Join-Path $unpacked 'exiftool(-k).exe') -Destination (Join-Path $dest 'exiftool.exe')
    Copy-Item -LiteralPath (Join-Path $unpacked 'exiftool_files') -Destination $dest -Recurse
    Set-Content -LiteralPath (Join-Path $dest 'VERSION') -Value $Version
    $installed = & (Join-Path $dest 'exiftool.exe') -ver
    if ($LASTEXITCODE -ne 0 -or $installed -ne $Version) { throw "ExifTool in $dest doesn't run as version $Version." }
    "Installed ExifTool $installed to $dest"
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
