# Creates the local self-signed code-signing certificate used by sign_release.ps1
# and trusts it for the current user. This is a per-machine convenience: it removes
# the "publisher could not be verified" prompt on this machine only and grants the
# build no public reputation. Run once per machine/profile.
$ErrorActionPreference = 'Stop'
$subject = 'CN=OldDays Dev (local), O=OldDays Hearthstone, C=CN'
$existing = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $subject -and $_.HasPrivateKey }
if (-not $existing) {
    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject -KeyUsage DigitalSignature -KeyAlgorithm RSA -KeyLength 2048 -HashAlgorithm SHA256 -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(10)
    Write-Output ('created ' + $cert.Thumbprint)
} else {
    $cert = $existing | Select-Object -First 1
    Write-Output ('reusing ' + $cert.Thumbprint)
}
$cerPath = Join-Path $env:TEMP 'olddays-codesign.cer'
Export-Certificate -Cert $cert -FilePath $cerPath -Force | Out-Null
Import-Certificate -FilePath $cerPath -CertStoreLocation Cert:\CurrentUser\Root | Out-Null
Import-Certificate -FilePath $cerPath -CertStoreLocation Cert:\CurrentUser\TrustedPublisher | Out-Null
Remove-Item $cerPath -Force
Write-Output ('thumbprint ' + $cert.Thumbprint + ' trusted for this user')
