"""Compara o app-server usado no Rizoma com codex exec, na mesma versão e modelo."""
import argparse
import json
from pathlib import Path
import subprocess as sp
import time

from fixtures import CASES,init,score
from run import CODEX,ENV,NO_WINDOW,json_lines,rizoma

MODEL="gpt-6.2-astra"
EFFORT="low"

def native(cwd):
    started=time.perf_counter()
    p=sp.Popen([str(CODEX),"exec","--json","--sandbox","workspace-write",
        "--skip-git-repo-check","--model",MODEL,"-c",f'model_reasoning_effort="{EFFORT}"',"-"],
        cwd=cwd,env=ENV,stdin=sp.PIPE,stdout=sp.PIPE,stderr=sp.DEVNULL,creationflags=NO_WINDOW)
    p.stdin.write(CASES["codigo"].encode()); p.stdin.close()
    first=None
    answer=""
    steps=fails=0
    usage={}
    for line in p.stdout:
        for row in json_lines(line.decode("utf-8",errors="replace")):
            if row.get("type")=="item.completed":
                item=row.get("item",{})
                if item.get("type")=="agent_message":
                    if first is None: first=int((time.perf_counter()-started)*1000)
                    answer=item.get("text",answer)
                if item.get("type") in ("command_execution","file_change","mcp_tool_call"):
                    steps+=1
                    fails+=item.get("status")=="failed" or item.get("exit_code") not in (None,0)
            if row.get("type")=="turn.completed":
                usage=row.get("usage",{})
    total,read,write=(usage.get(k) for k in ("input_tokens","cached_input_tokens","cache_write_input_tokens"))
    tokens=dict(input_total=total,cache_read=read,cache_write=write,output=usage.get("output_tokens"),
        uncached=total-read-(write or 0) if total is not None and read is not None else None)
    return dict(ok=p.wait()==0 and bool(usage),ms=int((time.perf_counter()-started)*1000),
        first_text_ms=first,answer=answer,steps=steps,tool_failures=fails,tokens=tokens)

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rizoma",type=Path,required=True); ap.add_argument("--work",type=Path,required=True)
    ap.add_argument("--report",type=Path,required=True); ap.add_argument("--rounds",type=int,default=1)
    args=ap.parse_args()
    results=[]
    for i in range(args.rounds):
        for arm in (["rizoma","nativo"] if i%2==0 else ["nativo","rizoma"]):
            cwd=args.work.resolve()/f"{i+1}-{arm}"; init(cwd,"codigo")
            try:
                r=rizoma(cwd,"codigo",args.rizoma.resolve(),provider="codex",model=MODEL,effort=EFFORT) if arm=="rizoma" else native(cwd)
                r["quality"]=score(cwd,"codigo",r.get("answer",""))
                r["pass"]=r["ok"] and all(r["quality"].values())
            except Exception as e:
                r=dict(ok=False,**{"pass":False},error=str(e))
            results.append(dict(arm=arm,round=i+1,**r))
            args.report.write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding="utf-8")
            print(arm,r["pass"],r.get("ms"),flush=True)

if __name__=="__main__":
    main()
