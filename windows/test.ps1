param([switch]$Capture, [string]$InstallDir)
$ErrorActionPreference='Stop'
$dir=Join-Path $PSScriptRoot 'bin\Release\net10.0-windows10.0.26100.0\win-x64'
if ($InstallDir) { $dir = (Resolve-Path $InstallDir).Path }
foreach($lang in 'hu','en'){
    $start=Get-Date
    $p=Start-Process -FilePath (Join-Path $dir PseudoNext.exe) -ArgumentList ("--self-test $lang" + $(if($Capture){" --capture"})) -WindowStyle Hidden -PassThru
    if(!$p.WaitForExit(100000)){ $p.Kill(); throw "Timeout $lang" }
    $log=Get-Item (Join-Path $dir "test-$lang.log")
    $lines=Get-Content $log.FullName
    $lines
    if($p.ExitCode -ne 0 -or $log.LastWriteTime -lt $start -or $lines[-1] -ne 'PASS'){ throw "Failed $lang $($p.ExitCode)" }
}
