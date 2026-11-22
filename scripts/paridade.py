#!/usr/bin/env python3
"""Varre o T3 v0.1.11 e o Rizoma e escreve PARIDADE-GERAL.md por área.

Uso (na pasta do código):
  python scripts/paridade.py
  python scripts/paridade.py --t3 _t3ref --rizoma . --out _ops/g-contratos/PARIDADE-GERAL.md

A tabela oficial dos 90% continua sendo PARIDADE.md, escrita à mão na pasta de controle.
Este arquivo é a conta por arquivo-fonte, para achar o que ainda não tem módulo.
"""

from __future__ import annotations

import argparse
from pathlib import Path

# Fora do denominador: não é o app local desktop.
FORA = (
    "mobile",
    "marketing",
    "electron",
    "relay",
    "device",
    "clerk",
    "telemetry",
    "guest",
    "remote",
    "tailscale",
    "ssh",
    "peer",
    "cloud",
    "observability",
)

AREAS = {
    "contratos": ["packages/contracts/src"],
    "shared": ["packages/shared/src"],
    "client-runtime": ["packages/client-runtime/src"],
    "estado": ["apps/web/src/state"],
    "rpc": ["apps/web/src/rpc"],
    "lib": ["apps/web/src/lib"],
    "hooks": ["apps/web/src/hooks"],
    "agenda": ["apps/server/src/scheduledTasks", "apps/server/src/scheduling"],
    "issues": ["packages/issue-tracker-linear/src", "apps/server/src/issue", "apps/server/src/triage"],
}

# Nome do arquivo T3 -> trechos que, se aparecerem no Rust, contam como portado.
PISTAS = {
    "scheduledTask": "agenda",
    "keybindings": "atalhos",
    "modelSelection": "modelos",
    "model.ts": "model",
    "issue.ts": "issues",
    "issueUrl": "linear",
    "settings": "ajustes",
    "orchestration": "OrchestrationCommand",
    "chatAttachment": "ChatAttachment",
    "baseSchemas": "TrimmedNonEmptyString",
    "triage": "triage",
    "rpc.ts": "dispatch",
    "thread": "Thread",
    "project": "project",
    "provider": "Provider",
    "terminal": "terminal",
    "git": "git",
    "preview": "previa",
    "checkpoint": "checkpoint",
    "notification": "avisos",
}


def fora(path: str) -> bool:
    low = path.replace("\\", "/").lower()
    return any(part in low for part in FORA)


def arquivos(raiz: Path, rels: list[str]) -> list[Path]:
    out: list[Path] = []
    for rel in rels:
        base = raiz / rel
        if not base.exists():
            continue
        for path in base.rglob("*"):
            if path.suffix not in {".ts", ".tsx"}:
                continue
            if path.name.endswith(".test.ts") or path.name.endswith(".test.tsx"):
                continue
            if ".d.ts" in path.name:
                continue
            out.append(path)
    return sorted(out)


def texto_rizoma(raiz: Path) -> str:
    partes = []
    src = raiz / "src"
    if not src.exists():
        return ""
    for path in src.rglob("*.rs"):
        try:
            partes.append(path.read_text(encoding="utf-8", errors="ignore"))
        except OSError:
            continue
    return "\n".join(partes)


def estado(rel: str, fonte: str) -> str:
    nome = Path(rel).name
    for chave, pista in PISTAS.items():
        if chave in nome or chave in rel:
            if pista in fonte:
                return "feito"
    # O módulo Rust com o mesmo tema no caminho.
    caule = Path(rel).stem.lower()
    if len(caule) >= 6 and caule in fonte.lower():
        return "parcial"
    return "falta"


def main() -> None:
    aqui = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser()
    parser.add_argument("--t3", default=str(aqui / "_t3ref"))
    parser.add_argument("--rizoma", default=str(aqui))
    parser.add_argument("--out", default=str(aqui / "_ops" / "g-contratos" / "PARIDADE-GERAL.md"))
    args = parser.parse_args()
    t3 = Path(args.t3)
    rizoma = Path(args.rizoma)
    fonte = texto_rizoma(rizoma)
    linhas = [
        "# Paridade geral por arquivo (gerado por scripts/paridade.py)",
        "",
        "Estados: feito, parcial, falta, fora. `fora` não entra na conta.",
        "A conta dos 90% da área está em PARIDADE.md, não nesta lista.",
        "",
        "| área | arquivo T3 | estado |",
        "| --- | --- | --- |",
    ]
    totais = {"feito": 0, "parcial": 0, "falta": 0, "fora": 0}
    for area, rels in AREAS.items():
        for path in arquivos(t3, rels):
            rel = path.relative_to(t3).as_posix()
            if fora(rel):
                marca = "fora"
            else:
                marca = estado(rel, fonte)
            totais[marca] += 1
            linhas.append(f"| {area} | `{rel}` | {marca} |")
    escopo = totais["feito"] + totais["parcial"] + totais["falta"]
    pontos = totais["feito"] + 0.5 * totais["parcial"]
    pct = (100 * pontos / escopo) if escopo else 0
    linhas.extend([
        "",
        f"Arquivos em escopo: {escopo}. Fora: {totais['fora']}.",
        f"Feito: {totais['feito']}. Parcial: {totais['parcial']}. Falta: {totais['falta']}.",
        f"Cobertura por arquivo: {pct:.1f}%.",
        "",
    ])
    destino = Path(args.out)
    destino.parent.mkdir(parents=True, exist_ok=True)
    destino.write_text("\n".join(linhas), encoding="utf-8")
    print(f"{destino} — {pct:.1f}% em {escopo} arquivos")


if __name__ == "__main__":
    main()
