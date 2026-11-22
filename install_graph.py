"""Publish the live Obsidian graph through the existing Rizoma plugin."""
import os
import subprocess
import sys
import tempfile
from pathlib import Path


HOOK = """    if(process.platform==='win32'&&process.env.LOCALAPPDATA){
      let timer;
      const sync=()=>{
        clearTimeout(timer);
        timer=setTimeout(()=>this.exportDesktopGraph().catch(error=>console.error('Rizoma graph:',error)),500);
      };
      this.register(()=>clearTimeout(timer));
      this.registerEvent(this.app.metadataCache.on('resolved',sync));
      for(const event of ['create','delete','rename'])this.registerEvent(this.app.vault.on(event,sync));
      this.app.workspace.onLayoutReady(sync);
      this.registerObsidianProtocolHandler('rizoma-graph',params=>{
        this.app.workspace.onLayoutReady(async()=>{
          sync();
          if(params.view==='native'){
            const existing=this.app.workspace.getLeavesOfType('graph')[0];
            if(existing){this.app.workspace.revealLeaf(existing);return;}
            await this.app.workspace.getLeaf('tab').setViewState({type:'graph',active:true});
          }
        });
      });
    }
"""
METHOD = """  async exportDesktopGraph(){
    const dir=path.join(process.env.LOCALAPPDATA,'Rizoma','desktop');
    const vault=this.app.vault.adapter.getBasePath();
    const settings=JSON.parse(await fs.promises.readFile(path.join(dir,'settings.json'),'utf8'));
    if(path.normalize(settings.vault).toLowerCase()!==path.normalize(vault).toLowerCase())return;
    const nodes=this.app.vault.getMarkdownFiles().map(file=>file.path).sort();
    const ids=new Map(nodes.map((name,index)=>[name,index]));
    const edges=[];
    for(const [source,targets] of Object.entries(this.app.metadataCache.resolvedLinks)){
      const from=ids.get(source);
      if(from===undefined)continue;
      for(const target of Object.keys(targets)){
        const to=ids.get(target);
        if(to!==undefined&&to!==from)edges.push([from,to]);
      }
    }
    const dest=path.join(dir,'obsidian-graph.json');
    const scratch=dest+'.'+process.pid+'.'+Date.now()+'.tmp';
    try{
      await fs.promises.writeFile(scratch,JSON.stringify({vault,nodes,edges}),'utf8');
      await fs.promises.rename(scratch,dest);
    }finally{
      await fs.promises.unlink(scratch).catch(()=>{});
    }
  }
"""

plugin = Path(sys.argv[1]) / ".obsidian/plugins/rizoma-agents/main.js"
previous = plugin.read_bytes()
source = previous.decode("utf-8-sig")
if "async exportDesktopGraph()" not in source:
    point = "    this.registerObsidianProtocolHandler('rizoma-agents',()=>this.open());"
    method = "  openDesktop(args=[]){"
    if source.count(point) != 1 or source.count(method) != 1:
        raise RuntimeError("Estrutura do plugin mudou.")
    source = source.replace(point, point + "\n" + HOOK).replace(method, METHOD + method)
    backup = Path(os.environ["LOCALAPPDATA"]) / "Rizoma/desktop/obsidian-main.pre-graph.js"
    if not backup.exists():
        backup.write_bytes(previous)
    fd, name = tempfile.mkstemp(prefix="graph-", suffix=".js", dir=plugin.parent)
    staged = Path(name)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as file:
            file.write(source)
        subprocess.run(["node", "--check", staged], check=True, timeout=10)
        if plugin.read_bytes() != previous:
            raise RuntimeError("O plugin mudou durante a atualização.")
        staged.replace(plugin)
    finally:
        staged.unlink(missing_ok=True)
