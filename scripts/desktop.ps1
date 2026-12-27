param([Parameter(ValueFromRemainingArguments=$true)][string[]]$TauriArgs)
$ErrorActionPreference='Stop'
# PowerShell consumes --debug as its common Debug parameter. Forward it back
# to Tauri so a requested isolated debug build cannot silently become release.
$forwardedTauriArgs=@($TauriArgs)
if($PSBoundParameters.ContainsKey('Debug') -and $PSBoundParameters['Debug'].IsPresent -and $forwardedTauriArgs -notcontains '--debug'){$forwardedTauriArgs+='--debug'}
$root=Split-Path $PSScriptRoot -Parent
$env:PATH="$(Join-Path $root '.tools\rust\bin');$(Join-Path $root '.tools\llvm-mingw-20261006-ucrt-x86_64\bin');$env:PATH"
$env:CARGO_HOME=Join-Path $root '.tools\cargo-home'
$env:CARGO_TARGET_DIR=Join-Path $root 'apps\desktop\src-tauri\target'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=Join-Path $root '.tools\rust\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS='-C linker-flavor=ld.lld -C link-self-contained=yes'
# LLVM windres creates its temp files through TMP/TEMP; the user's default
# temp directory is not writable from this shell context on this machine.
$tmp=Join-Path $root '.tools\tmp'
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:TMP=$tmp
$env:TEMP=$tmp
Push-Location (Join-Path $root 'apps\desktop')
try{& node (Join-Path $root 'apps\desktop\node_modules\@tauri-apps\cli\tauri.js') @forwardedTauriArgs;$result=$LASTEXITCODE}finally{Pop-Location}
# This workspace inherits Low integrity. Without an explicit Medium label, a
# freshly built release executable can trigger Windows Open File warnings.
if ($result -eq 0 -and $forwardedTauriArgs -contains 'build' -and $forwardedTauriArgs -notcontains '--debug') {
    $release = Join-Path $env:CARGO_TARGET_DIR 'release'
    $exe = Join-Path $release 'classic-desktop.exe'
    if (Test-Path -LiteralPath $exe -PathType Leaf) {
        & icacls $release /setintegritylevel '(OI)(CI)M'
        if ($LASTEXITCODE -ne 0) { throw 'Failed to set Medium integrity on release directory' }
        & icacls $exe /setintegritylevel M
        if ($LASTEXITCODE -ne 0) { throw 'Failed to set Medium integrity on release executable' }
    }
}
exit $result
