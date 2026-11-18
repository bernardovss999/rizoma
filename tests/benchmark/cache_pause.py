"""Lê a gravação de cache em uma conversa retomada logo e depois de uma pausa."""
import argparse
import json
from pathlib import Path
import time

from run import rizoma
from fixtures import init

PROMPT = "Leia dados.md. Responda à pergunta com apenas o número registrado: quantos pedidos compõem a amostra?"

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rizoma",type=Path,required=True)
    ap.add_argument("--work",type=Path,required=True)
    ap.add_argument("--report",type=Path,required=True)
    ap.add_argument("--pause-seconds",type=int,default=315)
    args=ap.parse_args()
    cwd=args.work.resolve()
    init(cwd,"resposta")
    rows=[]
    session_id=None
    for phase,pause in [("nova",0),("quente",0),("apos_pausa",args.pause_seconds)]:
        started_pause=time.monotonic()
        if pause: time.sleep(pause)
        idle=round(time.monotonic()-started_pause,2)
        result=rizoma(cwd,"resposta",args.rizoma.resolve(),prompt=PROMPT,resume=session_id)
        session_id=result.get("session_id")
        row={k:result.get(k) for k in ("ok","ms","first_text_ms","tokens","cost_usd","steps","error")}
        row.update(phase=phase,paused_seconds=idle,quality=result.get("answer","").strip() in ("1.240","1240"))
        rows.append(row)
        args.report.write_text(json.dumps(rows,indent=2,ensure_ascii=False),encoding="utf-8")
        print(phase,result["ok"],flush=True)
        if not session_id:
            break

if __name__=="__main__":
    main()
