param([string]$Compiler = "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe")
$ErrorActionPreference = 'Stop'
Push-Location "$PSScriptRoot\.."
try {
    $out = Join-Path $PWD "target\package-$([guid]::NewGuid())"
    $payload = "$out\payload"
    cargo +stable build --release --locked
    if ($LASTEXITCODE) { throw 'Cargo build failed' }
    $compact = @(
        '-p:WindowsAppSDKSelfContained=true'
        '-p:CompactInstaller=true'
        "-p:NuGetLockFilePath=$PWD\windows\packages.compact.lock.json"
    )
    dotnet restore windows/PszKod.csproj --locked-mode -r win-x64 -p:SelfContained=true @compact
    if ($LASTEXITCODE) { throw 'Restore failed' }
    dotnet publish windows/PszKod.csproj -c Release -r win-x64 --no-restore --self-contained true @compact -p:DebugType=None "-p:BaseOutputPath=$out\build\" -o $payload
    if ($LASTEXITCODE) { throw 'Publish failed' }
    # The WinUI build emits these beside the executable but omits them from publish.
    $build = (Resolve-Path "$out\build\Release\net*\win-x64").Path
    Copy-Item "$build\*.xbf","$build\PseudoNext.pri" $payload
    foreach ($resource in 'App.xbf','HelpView.xbf','MainWindow.xbf','PseudoNext.pri','engine\pszkod.exe') {
        if (!(Test-Path "$payload\$resource")) { throw "Missing $resource" }
    }
    & $Compiler "-DPayload=$payload" packaging/setup.iss
    if ($LASTEXITCODE) { throw 'Inno Setup failed' }
} finally { Pop-Location }
