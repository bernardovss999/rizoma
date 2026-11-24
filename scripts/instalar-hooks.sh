#!/usr/bin/env bash
set -euo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
git -C "$RAIZ" config core.hooksPath .githooks
chmod +x "$RAIZ/.githooks/pre-commit" "$RAIZ/.githooks/pre-push" "$RAIZ/scripts/testar.sh" "$RAIZ/scripts/instalar-hooks.sh" 2>/dev/null || true
echo "Hooks instalados em .githooks (pre-commit e pre-push) via core.hooksPath."
