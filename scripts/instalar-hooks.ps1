$ErrorActionPreference = "Stop"
$Raiz = Split-Path -Parent $PSScriptRoot
git -C $Raiz config core.hooksPath .githooks
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Hooks instalados em .githooks (pre-commit e pre-push) via core.hooksPath."
