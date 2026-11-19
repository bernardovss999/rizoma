"""Compara o caminho print com o terminal nativo numa tarefa 100% local."""
import argparse
import datetime as dt
import json
from pathlib import Path
import queue
import re
import subprocess as sp
import threading
import time
import uuid

from run import CLAUDE, CLAUDE_FLAGS, ENV, NO_WINDOW, json_lines, claude_usage
from fixtures import init

PROMPT = (
    "Leia dados.md e informe nesta ordem: pedidos na amostra, percentual reprocessado, "
    "tempo mediano de atualização e percentual duplicado. Não edite arquivos. "
    "Em uma linha separada, encerre com RIZOMA_BENCH_FIM."
)
KEYS = ["uncached","cache_read","cache_write","output"]

def snapshot(cwd):
    call = sp.run([str(CLAUDE),"-p","--output-format","json",*CLAUDE_FLAGS],
                  input=b"/usage",cwd=cwd,env=ENV,capture_output=True,timeout=30,creationflags=NO_WINDOW)
    try:
        text = json.loads(call.stdout)["result"]
    except (ValueError, KeyError):
        return {"error":"A consulta /usage não retornou dados."}
    lines = []
    for line in text.splitlines():
        if match := re.match(r"(Current (?:session|week)[^:]*): ([\d.]+)% used.*?resets (.+)",line):
            lines.append({"window":match[1],"pct":float(match[2]),"reset":match[3]})
    return {"windows":lines}

def print_cli(cwd):
    start=time.perf_counter()
    call=sp.run([str(CLAUDE),"-p","--output-format","stream-json","--verbose","--include-partial-messages",*CLAUDE_FLAGS,
                 "--permission-mode","dontAsk","--allowedTools","Read,Glob,Grep"],
                input=PROMPT.encode(),cwd=cwd,env=ENV,capture_output=True,timeout=150,creationflags=NO_WINDOW)
    events=list(json_lines(call.stdout.decode("utf-8",errors="replace")))
    result=next((e for e in reversed(events) if e.get("type")=="result"),{})
    return {"ok":call.returncode==0 and result.get("is_error") is False,"answer":result.get("result",""),
            "ms":int((time.perf_counter()-start)*1000),"tokens":claude_usage(result.get("usage",{})),
            "model":list(result.get("modelUsage",{})),
            "rate_limit_events":[{k:v for k,v in e.get("rate_limit_info",{}).items() if k in
             ("rateLimitType","utilization","resetsAt","unifiedWindows")} for e in events if e.get("type")=="rate_limit_event"]}

def tui(cwd):
    from winpty import PtyProcess
    session=str(uuid.uuid4())
    start=time.perf_counter()
    command=[str(CLAUDE),*CLAUDE_FLAGS,"--session-id",session,"--permission-mode","dontAsk","--allowedTools","Read,Glob,Grep"]
    process=PtyProcess.spawn(command,cwd=str(cwd),env=ENV,dimensions=(36,100))
    output=queue.SimpleQueue()
    def read():
        try:
            while process.isalive():
                output.put(process.read(4096))
        except (EOFError,OSError):
            pass
    threading.Thread(target=read,daemon=True).start()
    project=Path.home()/".claude/projects"
    screen=""
    accepted_trust=False
    accepted_theme=False
    acknowledged_intro=False
    sent=False
    result=None
    try:
        while time.perf_counter()-start<85:
            try:
                screen=(screen+output.get(timeout=0.2))[-10000:]
            except queue.Empty:
                pass
            cleaned=re.sub(r"\x1b\[[0-?]*[ -/]*[@-~]","",screen)
            cleaned=re.sub(r"\s+","",cleaned).casefold()
            if not accepted_theme and "choosethetextstyle" in cleaned:
                process.write("\r")  # Auto, a opção inicial de tema do teste.
                accepted_theme=True
                screen=""
                continue
            if not acknowledged_intro and "codeyoutrust" in cleaned and re.search(r"pressenter.{0,8}continue",cleaned):
                process.write("\r")
                acknowledged_intro=True
                screen=""
                continue
            if not accepted_trust and any(s in cleaned for s in ("trustthisfolder","trustthecontents","trustthisdirectory","oneyoutrust")):
                process.write("\r")  # Somente o repositório de teste que o runner acabou de criar.
                accepted_trust=True
                screen=""
                continue
            if not sent and any(marker in cleaned for marker in ("forshortcuts","claudecodev","?forshortcuts")):
                process.write(PROMPT)
                process.write("\r")
                sent=True
            path=next(project.glob(f"*/{session}.jsonl"),None)
            if path is None:
                continue
            messages={}
            for line in json_lines(path.read_text(encoding="utf-8",errors="replace")):
                message=line.get("message",{})
                if line.get("type")=="assistant" and message.get("id") and not line.get("isSidechain"):
                    messages[message["id"]]=message
            texts=[c.get("text","") for message in messages.values() for c in message.get("content",[]) if c.get("type")=="text"]
            answer="\n\n".join(texts)
            if "RIZOMA_BENCH_FIM" not in answer:
                continue
            usage=[claude_usage(m["usage"]) for m in messages.values() if "usage" in m]
            tokens={key:sum(u[key] for u in usage) if usage and all(u[key] is not None for u in usage) else None for key in KEYS}
            result={"ok":True,"answer":answer,"ms":int((time.perf_counter()-start)*1000),"tokens":tokens,
                    "model":sorted({m["model"] for m in messages.values() if m.get("model") and m["model"]!="<synthetic>"})}
            break
    finally:
        process.close(force=True)
    if result is None:
        result={"ok":False,"error":"O terminal não registrou a resposta com o marcador esperado."}
    result.update(onboarding_theme=accepted_theme,onboarding_intro=acknowledged_intro,workspace_trust=accepted_trust,prompt_submitted=sent)
    return result

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--work",type=Path,required=True)
    ap.add_argument("--report",type=Path,required=True)
    ap.add_argument("--rounds",type=int,default=1)
    args=ap.parse_args()
    results=[]
    for i in range(args.rounds):
        for run in ([print_cli,tui] if i%2==0 else [tui,print_cli]):
            cwd=args.work.resolve()/f"{i+1}-{run.__name__}"
            init(cwd,"resposta")
            baseline=snapshot(cwd)
            try: result=run(cwd)
            except Exception as error: result={"ok":False,"error":str(error)}
            after=snapshot(cwd)
            answer=result.pop("answer","")
            result.update(arm=run.__name__,round=i+1,before=baseline,after=after,quality={
                "amostra":bool(re.search(r"(?:1[. ]?240)",answer)),
                "reprocessamento":"18%" in answer, "mediana":bool(re.search(r"42\s*s",answer)),
                "duplicados":"7%" in answer, "marcador":"RIZOMA_BENCH_FIM" in answer,
            })
            results.append(result)
            args.report.write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding="utf-8")
            print(run.__name__,result["ok"],flush=True)

if __name__=="__main__":
    main()
