"""Install two commands into the existing Rizoma plugin, preserving a backup."""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


COMMANDS = """
    this.addCommand({id:'open-rizoma-desktop',name:'Abrir Rizoma Desktop',callback:()=>this.openDesktop()});
    this.addCommand({id:'pass-current-note',name:'Levar nota atual para um agente',checkCallback:checking=>{
      const active=this.app.workspace.getActiveFile();
      if(!active||active.extension!=='md')return false;
      if(!checking)this.openDesktop(['--pass-note',active.path]);
      return true;
    }});
"""
METHOD = """
  openDesktop(args=[]){
    if(process.platform!=='win32'||!process.env.LOCALAPPDATA){new Notice('Rizoma Desktop está instalado no Windows.');return;}
    const exe=path.join(process.env.LOCALAPPDATA,'Rizoma','desktop','Rizoma.exe');
    if(!fs.existsSync(exe)){new Notice('Rizoma Desktop não foi encontrado nesta máquina.');return;}
    const desktop=spawn(exe,args,{detached:true,stdio:'ignore',shell:false});
    desktop.on('error',error=>new Notice('Não foi possível abrir o Rizoma Desktop: '+error.message));
    desktop.unref();
  }
"""


def main() -> None:
    root = Path(sys.argv[1])
    plugin = root / ".obsidian/plugins/rizoma-agents/main.js"
    previous = plugin.read_bytes()
    text = previous.decode("utf-8-sig")
    if "id:'pass-current-note'" in text:
        print("Os comandos já constam do plugin.")
        return
    marker = "    this.registerObsidianProtocolHandler('rizoma-agents',()=>this.open());"
    method_marker = "  async open(){let leaf="
    if text.count(marker) != 1 or text.count(method_marker) != 1:
        raise RuntimeError("A estrutura do plugin mudou; alteração não aplicada.")
    output = text.replace(marker, COMMANDS.lstrip("\n") + marker, 1)
    output = output.replace(method_marker, METHOD.lstrip("\n") + method_marker, 1)
    app = Path(os.environ["LOCALAPPDATA"]) / "Rizoma" / "desktop"
    if not (app / "Rizoma.exe").is_file():
        raise FileNotFoundError("Instale o executável antes de habilitar os comandos no vault.")
    with tempfile.TemporaryDirectory(prefix="plugin-check-", dir=app) as work:
        test_file = Path(work) / "main.js"
        test_file.write_text(output, encoding="utf-8")
        subprocess.run([shutil.which("node") or "node", "--check", test_file], check=True, timeout=10)
    if plugin.read_bytes() != previous:
        raise RuntimeError("O plugin foi editado durante a verificação.")
    backup = app / "obsidian-main.pre-desktop.js"
    if not backup.exists():
        with backup.open("xb") as file:
            file.write(previous)
    fd, name = tempfile.mkstemp(prefix="rizoma-desktop-", suffix=".js", dir=plugin.parent)
    staged = Path(name)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as file:
            file.write(output)
        staged.replace(plugin)
    finally:
        staged.unlink(missing_ok=True)
    print("Dois comandos do Rizoma Desktop gravados e verificados.")


if __name__ == "__main__":
    main()
