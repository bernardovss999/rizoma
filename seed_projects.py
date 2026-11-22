"""Register the locally identified projects without importing conversation bodies."""
import json
import os
import subprocess
from pathlib import Path


PROJECTS = [
    ("rizoma", "Rizoma", ["Obsidian", "OpenBot", "Claude Code", "Codex"],
     "Vault aberto no Obsidian, projeto local do Claude Code e sessão do Codex que implantou o Rizoma Desktop. OpenBot é o destino principal das passagens."),
    ("sett-company", "Sett Company", ["OpenBot", "Codex"],
     "Workspace OpenBot da Sett Company e diretório de trabalho Sett/artes em duas sessões locais do Codex."),
    ("sett-digital", "Sett Digital", ["OpenBot", "Claude Code"],
     "OpenBot/Shared/Sett-Sites/projetos/sett-digi e diretórios Sett Digital, Sett Digital/PAINEL e sett-digi-celular no Claude Code."),
    ("pitangui-fernandes", "Pitangui Fernandes Engenharia", ["OpenBot", "Claude Code"],
     "Pastas pitangui-* e pitanguifernandes* do OpenBot; diretório Pitangui Fernandes Engenharia no Claude Code. Revisões e módulos agrupados no projeto."),
    ("recrutamento-selecao", "Assistente de Recrutamento e Seleção", ["Codex"],
     "Projeto registrado retornado por list_projects no aplicativo do Codex."),
    ("fotos-360", "Fotos 360 Graus", ["Claude Code"],
     "Diretório de trabalho FOTOS 360 GRAUS no histórico local do Claude Code."),
]
for slug, label in [
    ("gustavo-correa", "Gustavo Correa"), ("estevan-furtado", "Estevan Furtado"),
    ("reabilita-em-casa", "Reabilita em Casa"), ("casa-viva-itacoa", "Casa Viva Itacoá"),
    ("casa-umbanda-xango-iemanja", "Casa de Umbanda de Xangô e Iemanjá"),
    ("printa", "Printa"), ("sabor-na-brasa", "Sabor na Brasa"), ("suud", "Suud"),
    ("barbearia-carvalho", "Barbearia Carvalho"),
]:
    PROJECTS.append((slug, label, ["Claude Code"], "Diretório de trabalho identificado nas sessões locais do Claude Code."))

root = Path(os.environ["LOCALAPPDATA"]) / "Rizoma/desktop"
env = {key: value for key, value in os.environ.items() if not key.startswith("AI_MEMORY_")}
base = [str(root / "ai-memory.exe")]


def run(action, slug, args, body=None):
    return subprocess.run(
        base + [action, "--data-dir", str(root / "ai-memory"), "--workspace", "local", "--project", slug] + args,
        input=body, capture_output=True, encoding="utf-8", timeout=15, env=env,
    )


catalog = []
for slug, title, origins, evidence in PROJECTS:
    page = ["--path", "notes/projeto.md"]
    previous = run("read-page", slug, page + ["--json"])
    if previous.returncode:
        if not any(marker in previous.stderr.casefold() for marker in ("404", "not found", "não encontrad")):
            raise RuntimeError(f"Falha lendo {slug}: {previous.stderr}")
        body = f"# {title}\n\n## Origem\n\n{evidence}\n\n## Continuidade\n\n"
        if slug == "rizoma":
            body += ("Projeto principal. Obsidian reúne as fontes e o grafo. OpenBot é o destino padrão da aba Passagens. "
                     "Use local/rizoma no AI Memory para guardar e recuperar passagens. Claude Code e Codex também consultam a ponte local. "
                     "O OpenBot recebe a passagem pela conversa escolhida enquanto o cadastro MCP do aplicativo estiver pendente. "
                     "A VPS está pausada para este projeto.\n\n"
                     "Fonte: Obsidian 00-inbox/agentes/conhecimento-f802c02020b8e6fd18be9c5d.md, linhas 13–24; decisões do usuário de 17/11/2026.\n")
        else:
            body += "Ficha de referência. As decisões, entregas e pendências devem ser acrescentadas com fonte quando o projeto for retomado.\n"
        written = run("write-page", slug, page + ["--title", title, "--kind", "fact", "--body", "-"], body)
        if written.returncode:
            raise RuntimeError(written.stderr)
    verified = run("read-page", slug, page + ["--json"])
    if verified.returncode or json.loads(verified.stdout)["project"] != slug:
        raise RuntimeError(f"Ficha não conferida: {slug}")
    catalog.append({"id": slug, "title": title, "origins": origins})
staging = root / "projects.tmp"
staging.write_text(json.dumps(catalog, ensure_ascii=False, indent=2), encoding="utf-8")
staging.replace(root / "projects.json")
print(f"{len(catalog)} fichas verificadas no AI Memory")
