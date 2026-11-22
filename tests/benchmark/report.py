"""Exporta métricas sem IDs de sessão, transcrições ou caminhos de execução."""
import argparse
import json
from pathlib import Path
import re
from statistics import median

LABELS={"rizoma":"Rizoma","nativo":"Claude Code (-p)","t3":"T3 Code","rizoma-controle":"Rizoma sem aviso"}
CASES={"codigo":"Código","design":"Design","resposta":"Resposta longa"}
FIELDS=("uncached","cache_read","cache_write","output")
HEAD="| Fluxo | Passaram | Nova | Cache lido | Cache gravado | Saída | Passos | Falhas | Primeiro texto (s) | Total (s) | US$ API |"

def read(root, filename):
    p=root/filename
    return json.loads(p.read_text(encoding="utf-8")) if p.is_file() else []

def num(v, digits=0):
    return "—" if v is None else f"{v:,.{digits}f}".replace(",", "_").replace(".", ",").replace("_", ".")

def med(rows, getter, digits=0):
    vals=[v for r in rows if (v:=getter(r)) is not None]
    return num(median(vals),digits) if vals else "—"

def ms(row, *fields):
    for key in fields:
        if row.get(key) is not None:
            return row[key]/1000
    return None

def measurements(root, rows):
    for row in rows:
        if row["arm"]!="rizoma": continue
        name=f"{row['round']}-{row['case']}-rizoma"
        before, after=(root/"passes"/f"{name}-{part}.json" for part in ("in","out"))
        if before.exists() and after.exists():
            elapsed=(after.stat().st_mtime_ns-before.stat().st_mtime_ns)//1_000_000
            if elapsed>=row.get("ms",0):
                row["app_cli_ms"]=elapsed

def table(title, groups):
    lines=[f"## {title}","",HEAD,"| "+" | ".join(["---"]*11)+" |"]
    for label, rows in groups:
        if not rows: continue
        fields=[med(rows,lambda r,k=k:r.get("tokens",{}).get(k)) for k in FIELDS]
        fields += [med(rows,lambda r:r.get("steps")),med(rows,lambda r:r.get("tool_failures")),
            med(rows,lambda r:ms(r,"first_text_ms"),2),med(rows,lambda r:ms(r,"app_cli_ms","ms"),2),
            med(rows,lambda r:r.get("cost_usd"),5)]
        lines.append(f"| {label} | {sum(r.get('pass',False) for r in rows)}/{len(rows)} | "+" | ".join(fields)+" |")
    return lines+[""]

def compact(rows):
    fields={"arm","case","round","ok","pass","quality","ms","app_cli_ms","first_text_ms","tokens","cost_usd",
            "effective_model","effort_effective","permission_mode","cache_ttl_ms","phase","paused_seconds",
            "before","after","rate_limit_events","approvals","file","steps","tool_failures","errors","model"}
    result=[]
    for row in rows:
        safe={k:v for k,v in row.items() if k in fields}
        if row.get("case")=="resposta" and "answer" in row:
            safe["words"]=len(re.findall(r"\b[\w%-]+\b",row["answer"]))
        result.append(safe)
    return result

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--work",type=Path,required=True)
    ap.add_argument("--output",type=Path,required=True)
    args=ap.parse_args()
    names=("resultado","t3-baixo","ab","cache","cota","codex","controles","resposta-verificada")
    main,t3,ab,cache,quota,codex,controls,response=[read(args.work,name+".json") for name in names]
    quota_initial=quota
    quota=read(args.work,"cota-interativa.json") or read(args.work,"cota-validada.json") or read(args.work,"cota-final.json") or quota
    codex_control=read(args.work,"codex-controle-final.json") or {}
    rows=[r for r in main if r["arm"]!="t3"]+t3
    measurements(args.work,rows)
    groups=[(f"{label} · {LABELS[arm]}",[r for r in rows if r["case"]==case and r["arm"]==arm])
            for case,label in CASES.items() for arm in ("rizoma","t3","nativo")]
    lines=[
        "# Rizoma v0.0.9 — testes e benchmark",
        "",
        "Rodada de 18/11/2026 no Windows. Suíte local com @cargo test --release --locked@. Os cenários que usam a assinatura ficam em comandos separados.",
        "",
        "## Controle do agente e verificação",
        "",
        "- O teste de worktrees cria duas conversas, edita uma e confere a cópia original e a outra. Cada conversa parte do último commit.",
        "- Turnos com edição conferem o Git no índice temporário usado para o diff. Uma suíte configurada também pode verificar respostas pelo stdin. Uma falha impede o envio automático da fila.",
        "- O painel Uso mostra passos, falhas, primeiro texto, pausa e tipos de tokens.",
        "",
    ]
    control_names={"aprovar":"Aprovar gravou o arquivo de teste","recusar":"Recusar impediu a gravação","orientar":"Orientar mudou a resposta no mesmo turno"}
    for r in controls:
        lines.append(f"- Claude Code · {control_names[r['case']]} {'· confirmado' if r.get('pass') else '· falhou'}.")
    if codex_control.get("pass"):
        lines.append("- Codex · a orientação alterou a resposta no mesmo turno e a saída chegou intacta.")
    if codex_control.get("approvals"):
        lines.append("- Codex · o app-server também encaminhou uma solicitação de aprovação no turno de teste.")
    lines+=["","## Método","",
        "Claude Code 2.1.327 e T3 Code 0.1.10, Sonnet 5.5 e esforço baixo. O log confirmou o esforço no T3. A rodada de esforço alto padrão ficou separada.",
        "",
        "Cada tentativa recebeu um repositório novo do mesmo snapshot e o mesmo pedido. Rizoma e Claude Code foram alternados. O T3 com esforço alinhado foi rodado depois. Catálogo de ferramentas, permissões e estado do cache variaram entre os fluxos.",
        "",
        "A tabela mostra medianas de todas as tentativas. O Rizoma inclui a verificação e, quando disponível, a preparação do ponto Git. O T3 usa o tempo pela CLI oficial. O custo em dólares é um equivalente de API, informado pelo CLI ou calculado pelo contador do turno principal e duração do cache. [Tarifas do Sonnet 5.5](https://platform.claude.com/docs/en/models/sonnet-5-5/overview)",
        "",
    ]
    lines+=table("Claude com esforço alinhado",groups)
    lines+=["Código foi testado por precisão, entradas inválidas e escopo. O design foi avaliado por critérios estruturais de HTML e CSS. A resposta longa foi conferida por extensão, seções, números, incerteza, método e reversão. A estética visual em navegador ficou sem validação.",""]
    if ab:
        lines+=table("Aviso da suíte configurada · A/B de código",
            [(LABELS[arm],[r for r in ab if r["arm"]==arm]) for arm in ("rizoma","rizoma-controle")])
        lines+=["Os dois braços usam o mesmo verificador. A ordem se inverte na segunda rodada. Só o aviso ao modelo muda.",""]
    if response:
        lines+=table("Resposta longa com guia e verificador",[("Rizoma com verificador",response)])
        lines+=["Teste à parte com a mesma tarefa, um alvo de cerca de 600 palavras na instrução salva e o gabarito ligado no próprio turno.",""]
    if cache:
        lines+=["## Cache depois da pausa","",
                "| Fase | Pausa (s) | Entrada nova | Lidos | Gravados | Qualidade |",
                "| --- | ---: | ---: | ---: | ---: | --- |"]
        for r in cache:
            t=r.get("tokens") or {}
            lines.append(f"| {r['phase']} | {num(r['paused_seconds'],1)} | {num(t.get('uncached'))} | {num(t.get('cache_read'))} | {num(t.get('cache_write'))} | {'Passou' if r.get('quality') else 'Falhou'} |")
        lines+=["", "A pausa mede a gravação observada em uma conversa retomada. O contador por si só não identifica a expiração de todo o cache.", ""]
    if quota:
        lines+=["## Assinatura de cinco horas",""]
        for r in quota:
            def session(label):
                return next((w["pct"] for w in r.get(label,{}).get("windows",[]) if w["window"]=="Current session"),None)
            before,after=(num(session(k),2)+"%" if session(k) is not None else "indisponível" for k in ("before","after"))
            lines.append(f"- {r['arm']} · execução {'concluída' if r.get('ok') else 'sem confirmação'}. Janela antes {before} e depois {after}.")
        lines+=["", "A primeira tentativa do TUI parou no fluxo inicial de configuração. A repetição está apresentada na tabela. A janela semanal é uma medição diferente. A ausência da janela ou a mesma porcentagem arredondada impede estimar a diferença de cota.", ""]
    if codex:
        lines+=table("Codex app-server e codex exec · código",
            [("Rizoma / Codex",[r for r in codex if r["arm"]=="rizoma"]),
             ("Codex exec",[r for r in codex if r["arm"]=="nativo"])])
    lines+=["## Reprodução","",
        "- Suíte local com @cargo test --release --locked@ na pasta @codigo@.",
        "- Comparação com @python tests/benchmark/run.py --help@. Use @RIZOMA_BENCH_CLAUDE@ para fixar o executável do Claude. A seleção padrão no servidor T3 isolado foi Sonnet 5.5 com @effort=low@.",
        "- @live_smoke.py@ valida aprovação e orientação. @cache_pause.py@ mede a gravação após pausa. @quota.py@ usa @pywinpty@ para o TUI. @response_gate.py@ executa a resposta com o verificador ativo.",
        "",
        "Os casos são pequenos e reproduzíveis. A medição sustenta apenas os resultados observados nestas tarefas.",
    ]
    args.output.mkdir(parents=True,exist_ok=True)
    report="\n".join(lines).replace("@",chr(96))+"\n"
    (args.output/"Benchmark-Rizoma-v0.0.9.md").write_text(report,encoding="utf-8")
    data={"claude":rows,"t3_padrao":[r for r in main if r["arm"]=="t3"],"aviso_verificador":ab,
          "cache":cache,"cota":quota,"cota_tentativa_inicial":quota_initial,
          "cota_onboarding":read(args.work,"cota-validada.json"),"codex":codex,
          "controles":controls,"controle_codex":[codex_control] if codex_control else [],"resposta_verificada":response}
    (args.output/"medicoes.json").write_text(json.dumps({k:compact(v) for k,v in data.items()},ensure_ascii=False,indent=2)+"\n",encoding="utf-8")

if __name__=="__main__":
    main()
