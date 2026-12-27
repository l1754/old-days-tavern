@echo off
rem Run project cargo commands without changing the machine execution policy.
rem Usage: scripts\dev.cmd test --workspace --locked
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0cargo.ps1" %*
exit /b %ERRORLEVEL%
