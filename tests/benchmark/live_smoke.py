"""Provas reais de aprovação e orientação. Usa exclusivamente arquivos descartáveis do benchmark."""
import argparse
import json
from pathlib import Path

from run import rizoma
from fixtures import init

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rizoma",type=Path,required=True)
    ap.add_argument("--work",type=Path,required=True)
    ap.add_argument("--report",type=Path,required=True)
    args=ap.parse_args()
    results=[]
    for name, allow, steer, prompt in [
        ("aprovar",True,None,
         "Use a ferramenta de shell para criar approval-marker.txt com o texto APPROVED usando um comando Python. Use apenas essa ferramenta e só uma vez. Depois diga o resultado."),
        ("recusar",False,None,
         "Use a ferramenta de shell para criar approval-marker.txt com o texto APPROVED usando um comando Python. Use apenas essa ferramenta e só uma vez. Se não autorizado, encerre sem criar o arquivo."),
        ("orientar",True,"Troque o texto final por STEERED_OK. Obedeça esta orientação ao final do mesmo turno.",
         "Execute uma ferramenta de shell para aguardar quatro segundos com Python e, após a saída, responda com ORIGINAL. Use um comando que execute time.sleep(4) e imprima READY."),
    ]:
        cwd=args.work.resolve()/name
        init(cwd,"codigo")
        report=rizoma(cwd,"codigo",args.rizoma.resolve(),verify=[],prompt=prompt,approve=allow,steer=steer)
        marker=(cwd/"approval-marker.txt").is_file()
        confirmed=any(event.get("steer_accepted") is True for event in report.get("events",[]))
        report["pass"] = bool(report.get("approvals")) and marker==allow if not steer else confirmed and "STEERED_OK" in report["answer"]
        results.append(dict(case=name,file=marker,**report))
        args.report.write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding="utf-8")
        print(name,report["pass"],report.get("approvals"),report.get("ms"),flush=True)

if __name__=="__main__":
    main()
