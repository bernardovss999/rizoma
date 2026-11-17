"""Lay out the user-local Rizoma runtime from a verified upstream release."""
import json
import os
import secrets
import shutil
import sys
from pathlib import Path


def create_once(path: Path, content: str) -> None:
    try:
        with path.open("x", encoding="utf-8") as file:
            file.write(content)
    except FileExistsError:
        pass


def main() -> None:
    local = Path(os.environ["LOCALAPPDATA"]) / "Rizoma" / "desktop"
    data = local / "ai-memory"
    data.mkdir(parents=True, exist_ok=True)
    binary = local / "ai-memory.exe"
    source = Path(sys.argv[1])
    if not binary.exists():
        shutil.copy2(source, binary)
        shutil.copy2(source.with_name("LICENSE"), local / "AI-Memory-LICENSE")
    elif binary.read_bytes() != source.read_bytes():
        raise RuntimeError("Já existe outro executável de AI Memory nesta instalação.")
    create_once(data / "local-token", secrets.token_hex(32))
    create_once(
        data / "config.toml",
        'language = "pt-BR"\n'
        'bind = "127.0.0.1:49376"\n'
        'allowed_hosts = ["127.0.0.1", "localhost"]\n'
        'embedding_provider = "none"\n'
        '\n[auto_improve.scheduler]\nenabled = false\n'
        '\n[auth]\nbearer_token_file = "local-token"\n',
    )
    create_once(
        local / "settings.json",
        json.dumps({"vault": sys.argv[2], "python": sys.executable, "port": 49376}, indent=2),
    )
    print(local)


if __name__ == "__main__":
    main()
