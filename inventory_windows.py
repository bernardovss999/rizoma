"""Inventory local binaries, app registrations, model caches and OpenBot metadata."""
import argparse
import datetime
import json
import os
import shutil
import sqlite3
import subprocess
import winreg
from pathlib import Path


def revision(root: Path) -> str:
    versions = sorted(
        (item.name for item in root.glob("win32-x64/*") if (item / "bin").is_dir()),
        key=lambda x: tuple(int(part) for part in x.split("-")[0].split(".") if part.isdigit()),
    )
    return ", ".join(versions)


def uninstall_entries() -> dict[str, str]:
    entries = {}
    for hive in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
        for key in (
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ):
            try:
                with winreg.OpenKey(hive, key) as base:
                    for i in range(winreg.QueryInfoKey(base)[0]):
                        with winreg.OpenKey(base, winreg.EnumKey(base, i)) as entry:
                            try:
                                name = str(winreg.QueryValueEx(entry, "DisplayName")[0])
                                version = str(winreg.QueryValueEx(entry, "DisplayVersion")[0])
                                entries[name] = version
                            except FileNotFoundError:
                                pass
            except FileNotFoundError:
                pass
    return entries


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    local = Path(os.environ["LOCALAPPDATA"])
    roaming = Path(os.environ["APPDATA"])
    home = Path.home()
    openbot = roaming / "OpenBot"
    runtime = openbot / "provider-runtimes"
    cfg = local / "Rizoma" / "desktop"
    apps, bots, sessions, servers = [], [], [], []
    apps_seen = set()

    def add(name: str, kind: str, detail: str) -> None:
        if name not in apps_seen:
            apps.append({"name": name, "kind": kind, "detail": detail})
            apps_seen.add(name)

    known_exes = {
        "OpenBot": local / "Programs/OpenBot/OpenBot.exe",
        "Grok Bot": local / "Programs/Grok Bot/Grok Bot.exe",
        "Perplexity": Path(os.environ["ProgramFiles"]) / "Perplexity/Perplexity.exe",
    }
    entries = uninstall_entries()
    for name in ("OpenBot", "Grok Bot", "Perplexity", "OpenCode", "Claude", "Antigravity", "Cursor",
                 "Windsurf", "LM Studio", "Ollama", "ChatGPT", "Hermes", "ComfyUI", "Jan", "Kiro"):
        version = next((v for label, v in entries.items()
                        if label.casefold() == name.casefold() or label.casefold().startswith(name.casefold() + " ")), "")
        if version or (name in known_exes and known_exes[name].is_file()):
            display = {"Claude": "Claude Desktop", "Cursor": "Cursor Desktop",
                       "OpenCode": "OpenCode Desktop", "Antigravity": "Antigravity Desktop"}.get(name, name)
            add(display, "Aplicativo", f"Instalação local registrada{f' · {version}' if version else ''}.")

    if list((local / "Programs/@opencodedesktop").glob("*/*.exe")):
        add("OpenCode Desktop", "Aplicativo", "Executável encontrado em Programs/@opencodedesktop.")
    if list((local / "Packages").glob("Claude_*")):
        add("Claude Desktop", "Aplicativo", "Pacote Windows detectado.")
    if list((local / "Packages").glob("OpenAI.Codex_*")):
        add("ChatGPT / Codex Desktop", "Aplicativo", "Pacote Windows do ChatGPT/Codex detectado.")
    if list((local / "Packages").glob("Microsoft.Copilot_*")):
        add("Microsoft Copilot", "Aplicativo", "Pacote Windows detectado.")
    if (Path(os.environ["ProgramFiles"]) / "Perplexity/pplx-sandbox-svc.exe").is_file():
        add("Perplexity", "Componente", "Executável do serviço de sandbox detectado; interface não validada.")
    if (home / "AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Hermes.lnk").is_file():
        add("Hermes Desktop", "Aplicativo", "Atalho do menu Iniciar detectado.")
    if (local / "Programs/DeepSeek Harness").is_dir():
        add("DeepSeek Harness", "Aplicativo", "Instalação local em Programs/DeepSeek Harness; conexão de memória a verificar.")

    for cli, name in (
        ("claude", "Claude Code"), ("codex", "Codex CLI"), ("hermes", "Hermes Agent"),
        ("opencode", "OpenCode CLI"), ("gemini", "Gemini CLI"), ("agy", "Antigravity CLI"),
        ("grok", "Grok Build"), ("cursor", "Cursor CLI"), ("ollama", "Ollama"),
        ("lms", "LM Studio CLI"), ("llama-cli", "llama.cpp"), ("aider", "Aider"),
        ("qwen", "Qwen Code"), ("goose", "Goose"), ("openclaw", "OpenClaw"),
    ):
        executable = shutil.which(cli)
        if not executable:
            continue
        if cli not in ("claude", "codex"):
            version = ""
        else:
            command = [executable, "--version"]
            if executable.lower().endswith(".cmd"):
                command = ["cmd.exe", "/D", "/C", "claude", "--version"]
            result = subprocess.run(command, capture_output=True, text=True, timeout=10)
            version = result.stdout.strip()[:110] if result.returncode == 0 else ""
        detail = f"No PATH desta sessão{f' · {version}' if version else ''}."
        if cli == "claude":
            settings = home / ".claude" / "settings.json"
            if settings.is_file():
                events = json.loads(settings.read_text(encoding="utf-8-sig")).get("hooks", {})
                registered = [event for event in ("UserPromptSubmit", "Stop")
                              if "rizoma-agents" in json.dumps(events.get(event, ""))]
                if registered:
                    detail += " Hooks Rizoma: " + ", ".join(registered) + "."
        add(name, "CLI", detail)

    for package in sorted(runtime.iterdir(), key=lambda p: p.name) if runtime.is_dir() else []:
        if package.name in ("bun", ".downloads"):
            continue
        if version := revision(package):
            add(package.name, "Runtime OpenBot", f"Versão em provider-runtimes: {version}. Perfil gerenciado pelo OpenBot.")

    for model in sorted((home / ".cache/huggingface/hub").glob("models--*")):
        parts = model.name.split("--", 2)
        if len(parts) == 3 and model.is_dir():
            add("/".join(parts[1:]), "Cache de modelo", "Cache Hugging Face; execução e completude não validadas.")
    for name, path in (("Gemini", home / ".gemini"), ("Cursor", home / ".cursor"),
                       ("Antigravity", roaming / "Antigravity"), ("Grok Bot", home / ".grokbot")):
        if path.is_dir() and not any(a["name"].startswith(name) and a["kind"] in ("CLI", "Aplicativo") for a in apps):
            add(f"{name} (dados locais)", "Vestígio", "Diretório de configuração encontrado.")

    db_path = openbot / "openbot.db"
    if db_path.is_file():
        db = sqlite3.connect(db_path.as_uri() + "?mode=ro", uri=True, timeout=5)
        with db:
            for model, raw in db.execute("SELECT model, agent_json FROM projection_agents ORDER BY sort_order, agent_id"):
                agent = json.loads(raw)
                if isinstance(agent.get("name"), str):
                    bots.append({"name": agent["name"], "model": model or ""})
            sessions = db.execute(
                "SELECT provider, COUNT(*) FROM projection_provider_sessions GROUP BY provider ORDER BY provider"
            ).fetchall()
            servers = db.execute(
                "SELECT name, transport, enabled FROM projection_mcp_servers ORDER BY name"
            ).fetchall()
        db.close()

    checked = datetime.date.today().strftime("%d/%m/%Y")
    inventory = {"checked": checked, "apps": apps, "bots": bots}
    cfg.mkdir(parents=True, exist_ok=True)
    staged = cfg / "inventory.tmp"
    staged.write_text(json.dumps(inventory, ensure_ascii=False, indent=2), encoding="utf-8")
    staged.replace(cfg / "inventory.json")
    body = [f"Leitura local em {checked}. Aplicativos, executáveis, registros de runtime e caches observados.",
            "", "## Aplicativos, runtimes e modelos", ""]
    body.extend(f"- **{a['name']}** ({a['kind']}) — {a['detail']}" for a in apps)
    body += ["", "## Bots cadastrados no OpenBot", ""]
    body.extend(f"- **{b['name']}** — {b['model']}" for b in bots)
    body += ["", "## Evidência operacional", "",
             "- Sessões por provedor na projeção local: " + ", ".join(f"{p} ({n})" for p, n in sessions) + ".",
             "- Cadastro MCP: " + ", ".join(f"{n} ({t}, {'habilitado' if e else 'desabilitado'})" for n, t, e in servers) + ".",
             "- O Claude direto e o Claude gerenciado pelo OpenBot ficam em instalações distintas.",
             "- Fonte OpenBot: openbot.db em modo somente leitura, projeções projection_agents, projection_provider_sessions e projection_mcp_servers; metadados de provider-runtimes.",
             "- Demais fontes: executáveis no PATH, Registro do Windows, diretórios de pacotes e nomes do cache Hugging Face.",
             "- O inventário registra evidência de presença. Aplicativos e caches não equivalem a autenticação, execução offline ou integração MCP.",
             "- A VPS está pausada para este projeto por pedido direto de 17/11/2026."]
    args.report.write_text("\n".join(body) + "\n", encoding="utf-8")
    print(f"{len(apps)} entradas de IA e {len(bots)} bots OpenBot")


if __name__ == "__main__":
    main()
