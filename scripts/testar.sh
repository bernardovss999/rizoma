#!/usr/bin/env bash
set -euo pipefail

MODO="${1:-rapido}"
RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RAIZ"

if ! command -v cargo >/dev/null 2>&1; then
  TC_PADRAO="/c/Users/berrr/Documents/Codex/2026-11-17/ent-o-eu-quero-que-voc/work/toolchain"
  if [ -x "$TC_PADRAO/cargo/bin/cargo" ] || [ -x "$TC_PADRAO/cargo/bin/cargo.exe" ]; then
    export RUSTUP_HOME="$TC_PADRAO/rustup"
    export CARGO_HOME="$TC_PADRAO/cargo"
    export PATH="$TC_PADRAO/cargo/bin:$TC_PADRAO/mingw/mingw64/bin:/c/Program Files/Git/mingw64/bin:$PATH"
  elif [ -d "$HOME/.cargo/bin" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
  else
    echo "Erro: cargo não encontrado no PATH." >&2
    exit 1
  fi
fi

export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
if [ -z "${CARGO_TARGET_DIR:-}" ] && [ -n "${LOCALAPPDATA:-}" ]; then
  if command -v cygpath >/dev/null 2>&1; then
    export CARGO_TARGET_DIR="$(cygpath -m "$LOCALAPPDATA")/rizoma-target"
  else
    export CARGO_TARGET_DIR="$LOCALAPPDATA/rizoma-target"
  fi
fi

CARGO_FLAGS=(--locked)
if [ "${RIZOMA_CI_ONLINE:-0}" != "1" ]; then
  CARGO_FLAGS+=(--offline)
fi

case "$MODO" in
  integridade)
    echo "==> [Rizoma] Verificando integridade da suíte..."
    cargo test "${CARGO_FLAGS[@]}" integridade_da_suite
    ;;
  ui)
    echo "==> [Rizoma] Rodando testes E2E/UI (egui_kittest)..."
    cargo test "${CARGO_FLAGS[@]}" desktop::ui_tests::
    cargo test "${CARGO_FLAGS[@]}" desktop::e2e_fluxos_criticos::
    ;;
  rapido)
    echo "==> [Rizoma] Verificação rápida (compilação + integridade + E2E críticos)..."
    cargo test "${CARGO_FLAGS[@]}" integridade_da_suite
    cargo test "${CARGO_FLAGS[@]}" tests::historico_tem_a_versao_atual
    cargo test "${CARGO_FLAGS[@]}" desktop::e2e_fluxos_criticos::
    ;;
  completo)
    echo "==> [Rizoma] Rodando suíte completa de regressão (test-threads=4)..."
    cargo test "${CARGO_FLAGS[@]}" -- --test-threads=4
    ;;
  *)
    echo "Uso: $0 [rapido|ui|integridade|completo]" >&2
    exit 2
    ;;
esac

echo "==> [Rizoma] Verificação '$MODO' concluída com sucesso."
