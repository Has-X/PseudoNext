$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    cargo +stable build --release --locked --manifest-path ..\Cargo.toml
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    dotnet restore --locked-mode
    if ($LASTEXITCODE) { throw 'Restore failed' }
    dotnet build -c Release --no-restore
    if ($LASTEXITCODE) { throw 'WinUI build failed' }
} finally { Pop-Location }
