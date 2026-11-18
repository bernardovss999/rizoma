"""Exemplo de verificador de uma conversa longa. Lê a resposta do Rizoma pelo stdin."""
import sys
from pathlib import Path
from fixtures import score

details = score(Path.cwd(), "resposta", sys.stdin.read())
failures = [k for k, ok in details.items() if not ok]
if failures:
    print("Critérios pendentes: " + ", ".join(failures), file=sys.stderr)
    sys.exit(1)
