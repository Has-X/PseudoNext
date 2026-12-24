@echo off
setlocal DisableDelayedExpansion
pushd "%~dp0.." || exit /b 1
wsl.exe -- bash windows/start-qt.sh %*
set "result=%errorlevel%"
popd
exit /b %result%
