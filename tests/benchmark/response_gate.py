"""Verifica uma resposta longa produzida ao vivo, usando o mesmo verificador do Início."""
import argparse
import json
from pathlib import Path
import sys

from fixtures import init, score
from run import rizoma

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rizoma",type=Path,required=True)
    ap.add_argument("--work",type=Path,required=True)
    ap.add_argument("--report",type=Path,required=True)
    ap.add_argument("--rounds",type=int,default=2)
    ap.add_argument("--no-fix",action="store_true",help="sem a rodada de autocorreção")
    args=ap.parse_args()
    rows=[]
    for i in range(args.rounds):
        cwd=args.work.resolve()/str(i+1)
        init(cwd,"resposta")
        verify = [sys.executable, "-B", "-X", "utf8", str(Path(__file__).with_name("verify_response.py").resolve())]
        result=rizoma(cwd,"resposta",args.rizoma.resolve(),verify=verify,stable_instructions=(
            "Para respostas com limite de palavras, mire aproximadamente o centro do intervalo. "
            "Quando a faixa for de 450 a 750 palavras, cerca de 600 palavras é o alvo de redação. "
            "Seja específico sobre evidência e hipóteses."),
            auto_fix=not args.no_fix)
        result["quality"]=score(cwd,"resposta",result["answer"])
        result["pass"]=result["ok"] and all(result["quality"].values())
        rows.append(dict(round=i+1,**result))
        args.report.write_text(json.dumps(rows,ensure_ascii=False,indent=2),encoding="utf-8")
        print(i+1,result["pass"],result.get("ms"),flush=True)

if __name__=="__main__":
    main()
