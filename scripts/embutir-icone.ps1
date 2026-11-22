# Embute a logo (assets/logos/rizoma.ico) e a versão no Rizoma.exe depois do `cargo build --release`.
# O toolchain GNU deste projeto não tem windres, então o recurso entra por pós-processamento com o rcedit.
# Uso: .\scripts\embutir-icone.ps1 -Exe <caminho\rizoma.exe> [-Versao 0.1.6]
param([Parameter(Mandatory)][string]$Exe, [string]$Versao = "0.1.6")
$ico = Join-Path $PSScriptRoot "..\assets\logos\rizoma.ico"
$tmp = Join-Path $env:TEMP "rcedit-tool"
New-Item -ItemType Directory -Force $tmp | Out-Null
Push-Location $tmp; if (-not (Test-Path node_modules\rcedit)) { npm init -y | Out-Null; npm install rcedit | Out-Null }; Pop-Location
& (Join-Path $tmp "node_modules\rcedit\bin\rcedit-x64.exe") $Exe --set-icon $ico --set-version-string ProductName Rizoma --set-version-string FileDescription Rizoma --set-file-version $Versao --set-product-version $Versao
if ($LASTEXITCODE -ne 0) { throw "rcedit falhou ($LASTEXITCODE)" }