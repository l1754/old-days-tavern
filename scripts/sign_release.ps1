# Signs the release binaries with the local self-signed code-signing certificate.
# The certificate is trusted only where it was imported into CurrentUser\Root and
# CurrentUser\TrustedPublisher (see scripts/make_signing_cert.ps1). It removes the
# "publisher could not be verified" prompt on this machine; it grants no public
# reputation. Always sign AFTER the build and BEFORE hashing the artifacts.
param(
    [string[]]$Files,
    [string]$Thumbprint = '998A7F1729835B5CAE209F8320A28E8BCFE5F491'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Thumbprint -eq $Thumbprint }
if (-not $cert) { throw ('signing certificate ' + $Thumbprint + ' is missing from Cert:\CurrentUser\My') }

if (-not $Files -or $Files.Count -eq 0) {
    $releases = Join-Path $root 'artifacts\releases'
    $latest = $null
    if (Test-Path $releases) {
        $latest = Get-ChildItem -LiteralPath $releases -Directory |
            Where-Object { $_.Name -match '^\d+\.\d+\.\d+$' } |
            Sort-Object { [version]$_.Name } |
            Select-Object -Last 1
    }
    $Files = @(
        (Join-Path $root 'apps\desktop\src-tauri\target\release\classic-desktop.exe')
    )
    if ($latest) {
        $Files += (Get-ChildItem -LiteralPath $latest.FullName -Filter '*.exe' -File | ForEach-Object { $_.FullName })
    }
}

$seen = @{}
foreach ($f in $Files) {
    if (-not $f) { continue }
    if (Test-Path -LiteralPath $f -PathType Container) {
        Get-ChildItem -LiteralPath $f -Filter '*.exe' -File | ForEach-Object { $seen[$_.FullName] = $true }
    } elseif (Test-Path -LiteralPath $f) {
        $seen[(Resolve-Path -LiteralPath $f).Path] = $true
    } else {
        Write-Output ('missing ' + $f)
    }
}

foreach ($path in $seen.Keys) {
    $null = Set-AuthenticodeSignature -FilePath $path -Certificate $cert -HashAlgorithm SHA256
    $check = Get-AuthenticodeSignature $path
    Write-Output ((Split-Path $path -Leaf) + ' -> ' + $check.Status + ' | ' + $check.SignerCertificate.Subject)
}
