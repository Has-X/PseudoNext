@echo off
setlocal DisableDelayedExpansion
set "exe=%~dp0bin\Release\net10.0-windows10.0.26100.0\win-x64\PseudoNext.exe"
if not exist "%exe%" (
    echo Run build.ps1 first
    exit /b 1
)
start "" "%exe%" %*
