# Uses a system Cargo if present, otherwise the verified project-local toolchain.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$localBin = Join-Path $root '.tools\rust\bin'
if (Test-Path (Join-Path $localBin 'cargo.exe')) {
    $env:PATH = "$localBin;$env:PATH"
    $llvmBin = Join-Path $root '.tools\llvm-mingw-20261006-ucrt-x86_64\bin'
    if (Test-Path $llvmBin) { $env:PATH = "$llvmBin;$env:PATH" }
    $env:CARGO_HOME = Join-Path $root '.tools\cargo-home'
    # LLD supports the Unicode workspace path; bundled GNU ld does not.
    $linker = Join-Path $root '.tools\rust\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe'
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $linker
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = '-C linker-flavor=ld.lld -C link-self-contained=yes'
    # Storage tests create unique directories under the process temp path. The
    # shell's default temp directory is not writable from the cargo child
    # context on this machine, so keep test scratch space inside the workspace.
    $tmp = Join-Path $root '.tools\tmp'
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    $env:TMP = $tmp
    $env:TEMP = $tmp
}
Push-Location $root
try {
    & cargo @args
    $result = $LASTEXITCODE
} finally {
    Pop-Location
}
exit $result
