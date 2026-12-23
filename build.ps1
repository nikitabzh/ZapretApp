$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$local=Join-Path (Split-Path $PSScriptRoot -Parent) '.rust-local'
if(Test-Path "$local\cargo\bin\cargo.exe"){
  $env:CARGO_HOME="$local\cargo"
  $env:RUSTUP_HOME="$local\rustup"
  $env:Path="$env:CARGO_HOME\bin;$env:Path"
}
cargo test --locked --release
if($LASTEXITCODE){throw 'Tests failed'}
cargo build --locked --release
if($LASTEXITCODE){throw 'Build failed'}
New-Item -ItemType Directory -Force portable | Out-Null
Copy-Item -LiteralPath target\release\zapret-desktop.exe,README.md -Destination portable -Force
$zip='ZapretDesktop-2.0.1-win-x64.zip'
Compress-Archive -LiteralPath portable\zapret-desktop.exe,portable\README.md -DestinationPath $zip -Force
foreach($file in @('portable\zapret-desktop.exe',$zip)){
 $hash=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
 "$hash  $(Split-Path $file -Leaf)" | Set-Content -Encoding ascii "$file.sha256"
 Write-Output "$file  $hash"
}
