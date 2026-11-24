param(
    [ValidateSet("rapido", "ui", "integridade", "completo")]
    [string]$Modo = "rapido",
    [switch]$Online
)

$ErrorActionPreference = "Stop"
$Raiz = Split-Path -Parent $PSScriptRoot
Set-Location $Raiz

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $TcPadrao = "C:\Users\berrr\Documents\Codex\2026-11-17\ent-o-eu-quero-que-voc\work\toolchain"
    if (Test-Path "$TcPadrao\cargo\bin\cargo.exe") {
        $env:RUSTUP_HOME = "$TcPadrao\rustup"
        $env:CARGO_HOME = "$TcPadrao\cargo"
        $env:Path = "$TcPadrao\cargo\bin;$TcPadrao\mingw\mingw64\bin;C:\Program Files\Git\mingw64\bin;$env:Path"
    } elseif (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") {
        $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
    } else {
        throw "cargo não encontrado no PATH nem em $TcPadrao."
    }
}

if (-not $env:CARGO_BUILD_JOBS) {
    $env:CARGO_BUILD_JOBS = "2"
}
if (-not $env:CARGO_TARGET_DIR) {
    if ($env:LOCALAPPDATA) {
        $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA "rizoma-target"
    }
}

$Flags = @("--locked")
if (-not $Online) {
    $Flags += "--offline"
}

function Invoke-CargoTest {
    param([string[]]$ArgsExtra)
    & cargo test @Flags @ArgsExtra
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
}

switch ($Modo) {
    "integridade" {
        Write-Host "==> [Rizoma] Verificando integridade da suíte de testes..."
        Invoke-CargoTest @("integridade_da_suite")
    }
    "ui" {
        Write-Host "==> [Rizoma] Rodando testes E2E/UI (egui_kittest)..."
        Invoke-CargoTest @("desktop::ui_tests::")
        Invoke-CargoTest @("desktop::e2e_fluxos_criticos::")
    }
    "rapido" {
        Write-Host "==> [Rizoma] Verificação rápida (compilação + integridade + E2E críticos)..."
        Invoke-CargoTest @("integridade_da_suite")
        Invoke-CargoTest @("tests::historico_tem_a_versao_atual")
        Invoke-CargoTest @("desktop::e2e_fluxos_criticos::")
    }
    "completo" {
        Write-Host "==> [Rizoma] Rodando suíte completa de regressão (test-threads=4)..."
        Invoke-CargoTest @("--", "--test-threads=4")
    }
}

Write-Host "==> [Rizoma] Verificação '$Modo' concluída com sucesso."
