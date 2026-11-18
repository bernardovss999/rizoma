"""Roda tarefas em sequência e grava métricas com o gabarito aplicado a cada resultado."""
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import sys
import time

from fixtures import CASES, CODE_CHECK, init, score

CLAUDE = Path(os.environ.get("RIZOMA_BENCH_CLAUDE", str(Path(os.environ["APPDATA"]) / "npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe")))
CODEX = max((Path(os.environ["LOCALAPPDATA"]) / "OpenAI/Codex/bin").glob("*/codex.exe"), key=lambda p: p.stat().st_mtime)
T3_ROOT = Path(os.environ["LOCALAPPDATA"]) / "Programs/t3code"
MODEL = "claude-sonnet-5-5"
EFFORT = "low"
CLAUDE_FLAGS = ["--model", MODEL, "--effort", EFFORT, "--setting-sources", "project,local", "--strict-mcp-config"]
NO_WINDOW = getattr(sp, "CREATE_NO_WINDOW", 0)
ENV = dict(os.environ, NO_COLOR="1", PYTHONUTF8="1", GIT_TERMINAL_PROMPT="0")

def json_lines(stdout):
    for line in stdout.splitlines():
        try:
            yield json.loads(line)
        except (ValueError, TypeError):
            continue

def iso(value):
    return dt.datetime.fromisoformat(value.replace("Z", "+00:00")).timestamp()

def native_claude(cwd, kind):
    cmd = [str(CLAUDE), "-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages",
           *CLAUDE_FLAGS, "--permission-mode", "dontAsk" if kind == "resposta" else "acceptEdits"]
    if kind == "resposta":
        cmd.extend(["--allowedTools", "Read,Glob,Grep"])
    started = time.perf_counter()
    p = sp.Popen(cmd, cwd=cwd, env=ENV, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.DEVNULL, creationflags=NO_WINDOW)
    p.stdin.write(CASES[kind].encode()); p.stdin.close()
    first = None
    answer = ""
    steps = fails = 0
    result = {}
    for record in p.stdout:
        records = list(json_lines(record.decode("utf-8", errors="replace")))
        if not records:
            continue
        event = records[0]
        if event.get("type") == "stream_event" and not event.get("parent_tool_use_id"):
            delta = event.get("event", {}).get("delta", {})
            if delta.get("type") == "text_delta":
                text = delta.get("text", "")
                if first is None and text.strip():
                    first = (time.perf_counter() - started) * 1000
                answer += text
        elif event.get("type") in ("user", "assistant"):
            content = event.get("message", {}).get("content", [])
            for item in content if isinstance(content, list) else []:
                steps += item.get("type") == "tool_use"
                fails += item.get("type") == "tool_result" and item.get("is_error") is True
        elif event.get("type") == "result":
            result = event
    return {"ok": p.wait() == 0 and result.get("is_error") is False, "ms":int((time.perf_counter()-started)*1000),
            "first_text_ms":int(first) if first is not None else None, "answer":result.get("result", answer),
            "steps":steps, "tool_failures":fails, "effective_model":list(result.get("modelUsage", {})),
            "tokens": claude_usage(result.get("usage", {})), "cost_usd":result.get("total_cost_usd")}

def claude_usage(u):
    return {"uncached":u.get("input_tokens"),"cache_read":u.get("cache_read_input_tokens"),
            "cache_write":u.get("cache_creation_input_tokens"),"output":u.get("output_tokens")}

def rizoma(cwd, kind, exe, **overrides):
    provider = overrides.get("provider", "claude")
    verify = []
    if kind == "codigo":
        verify = [sys.executable, "-B", "-c", CODE_CHECK]
    case = dict(provider=provider, exe=str(CLAUDE if provider=="claude" else CODEX), cwd=str(cwd),
                prompt=CASES[kind], model=MODEL, effort=EFFORT, isolated=provider=="claude",
                verify=verify, read_only=kind=="resposta",
                # v0.0.10: o Início abre o Claude enquanto a pessoa digita; o relógio começa no envio.
                prewarm_ms=3000 if provider=="claude" else 0,
                # v0.0.10: verificação reprovada ganha uma rodada de correção na mesma sessão (gasto somado).
                auto_fix=True)
    case.update(overrides)
    entry, out = cwd.parent / f"{cwd.name}-in.json", cwd.parent / f"{cwd.name}-out.json"
    entry.write_text(json.dumps(case, ensure_ascii=False), encoding="utf-8")
    started=time.perf_counter()
    sp.run([str(exe),"--bench-turn",str(entry),str(out)], cwd=cwd, env=ENV, check=True, timeout=265, creationflags=NO_WINDOW)
    elapsed=round(1000*(time.perf_counter()-started))
    report = json.loads(out.read_text(encoding="utf-8"))
    report["app_cli_ms"] = elapsed
    for ev in report.get("events", []):
        if ev.get("details"):
            report["tokens"] = {**ev["details"], "output":ev["output_tokens"]}
            report["cost_usd"] = ev.get("cost_usd")
    if report.get("tokens_total") and all(v is not None for v in report["tokens_total"].values()):
        report["tokens"] = report["tokens_total"]
        report["cost_usd"] = report.get("cost_total")
    report["answer"] = report.pop("text","")
    return report

def t3(cwd, kind, data):
    launcher = [str(T3_ROOT/"T3 Code (Beta).exe"), str(T3_ROOT/"resources/server.asar/apps/server/dist/bin.mjs")]
    env = dict(ENV, ELECTRON_RUN_AS_NODE="1", T3CODE_HOME=str(data), T3CODE_DESKTOP_CLI_LAUNCHER="1")
    add = sp.run([*launcher, "project", "add", str(cwd)], env=env, capture_output=True, timeout=60, creationflags=NO_WINDOW)
    if add.returncode:
        raise RuntimeError(add.stderr.decode("utf-8", errors="replace").strip()[-500:])
    started = time.perf_counter()
    start_unix = time.time()
    model_flags = [] if os.environ.get("RIZOMA_BENCH_T3_DEFAULT") else ["--provider","claude-bench","--model",MODEL]
    call = sp.run([*launcher,"thread","start",*model_flags,"--wait","--json",str(cwd),"-"],
                  input=CASES[kind].encode(), env=env, capture_output=True, timeout=240, creationflags=NO_WINDOW)
    elapsed = int((time.perf_counter()-started)*1000)
    out, err = map(lambda b: b.decode("utf-8", errors="replace"), [call.stdout, call.stderr])
    try:
        summary = json.loads(out)
    except ValueError:
        summary = {}
    if not isinstance(summary, dict):
        summary = {}
    thread = summary.get("threadId") or summary.get("thread", {}).get("id")
    report = {"ok":call.returncode==0, "ms":elapsed, "thread":thread,"answer":summary.get("text") or summary.get("reply") or "",
              "error":err[-600:] if call.returncode else ""}
    if thread:
        extract_t3(data, thread, report, start_unix)
    return report

def extract_t3(data, thread, report, start_unix=None):
    db = data / "userdata/statev2.sqlite"
    with sqlite3.connect(db.as_uri()+"?mode=ro", uri=True, timeout=5) as con:
        turns = con.execute(
            "select started_at,completed_at,payload_json from orchestration_v2_projection_provider_turns where thread_id=? order by ordinal",
            (thread,),
        ).fetchall()
        if turns:
            turn = json.loads(turns[-1][2])
            usage = turn.get("turnTokenUsage", {})
            total, read, write = (usage.get(k) for k in ("inputTokens","cachedInputTokens","cacheCreationTokens"))
            report["tokens"] = {
                "uncached": total-read-write if None not in (total,read,write) else None,
                "cache_read":read, "cache_write":write, "output":usage.get("outputTokens"),
                "reasoning":usage.get("reasoningTokens"),
            }
            report["effective_model"] = turn.get("model", "")
            report["cache_ttl_ms"] = turn.get("tokenUsage",{}).get("promptCacheTtlMs")
            report["provider_ms"] = round(1000*(iso(turns[-1][1])-iso(turns[0][0]))) if turns[-1][1] else None
            report["provider_started_at"] = turns[0][0]
        rows = con.execute(
            "select created_at, updated_at, payload_json,search_text from orchestration_v2_projection_messages where thread_id=? and role='assistant' order by created_at",
            (thread,)).fetchall()
        if rows:
            if rows[-1][3]:
                report["answer"] = rows[-1][3]
            else:
                payload = json.loads(rows[-1][2])
                report["answer"] = payload.get("text", report["answer"])
        items = con.execute(
            "select type,status,payload_json from orchestration_v2_projection_turn_items where thread_id=?",(thread,)
        ).fetchall()
        work = [(status,json.loads(payload)) for typ,status,payload in items if any(k in typ.lower() for k in ("tool","command","file_change"))]
        report["steps"] = len(work)
        report["tool_failures"] = sum(s in ("failed","error") or w.get("exitCode") not in (None,0) for s,w in work)
    log = data / "userdata/logs/provider" / ("events." + thread.replace(":", "-") + ".log")
    if log.exists():
        for line in log.read_text(encoding="utf-8",errors="replace").splitlines():
            try:
                payload = json.loads(line[line.index("{"):])["event"]["payload"]
            except (ValueError, KeyError):
                continue
            kind = payload.get("type")
            if kind == "query.open":
                report["effort_effective"] = payload.get("options",{}).get("effort")
                report["permission_mode"] = payload.get("options",{}).get("permissionMode")
            if kind == "result" and isinstance(payload.get("total_cost_usd"),(float,int)):
                report["cost_usd"] = payload["total_cost_usd"]
            if kind == "stream_event" and not payload.get("parent_tool_use_id") and "first_text_ms" not in report:
                delta = payload.get("event",{}).get("delta",{})
                if delta.get("type")=="text_delta" and delta.get("text","").strip():
                    first_ts = iso(line[1:line.index("]")])
                    if start_unix is not None:
                        report["first_text_ms"] = round(1000*(first_ts-start_unix))
                    if report.get("provider_started_at"):
                        report["first_model_text_ms"] = round(1000*(first_ts-iso(report["provider_started_at"])))
    if report.get("cost_usd") is None and all(report.get("tokens",{}).get(k) is not None for k in ("uncached","cache_read","cache_write","output")):
        counts = report["tokens"]
        write_price = 4 if report.get("cache_ttl_ms")==3600000 else 2.5
        report["cost_usd"] = (2*counts["uncached"] + .10*counts["cache_read"] + write_price*counts["cache_write"] + 10*counts["output"])/1e6
        report["cost_source"] = "US$ equivalentes pela tabela Sonnet 5.5 e TTL observado; inclui o turno principal"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rizoma", type=Path, required=True)
    ap.add_argument("--t3-data", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--report", type=Path, required=True)
    ap.add_argument("--rounds", type=int, default=2)
    ap.add_argument("--arms", default="t3,rizoma,nativo")
    ap.add_argument("--cases", default="codigo,design,resposta")
    args = ap.parse_args()
    arms, cases = args.arms.split(","), args.cases.split(",")
    report = []
    for round_ in range(args.rounds):
        for kind in cases:
            for arm in arms if round_ % 2 == 0 else arms[::-1]:
                cwd = args.work.resolve() / f"{round_+1}-{kind}-{arm}"
                try:
                    init(cwd, kind)
                    result = {"t3":lambda: t3(cwd,kind,args.t3_data.resolve()),
                              "rizoma":lambda:rizoma(cwd,kind,args.rizoma.resolve()),
                              "rizoma-controle":lambda:rizoma(cwd,kind,args.rizoma.resolve(),no_verifier_guidance=True),
                              "rizoma-frio":lambda:rizoma(cwd,kind,args.rizoma.resolve(),prewarm_ms=0),
                              "rizoma-sem-correcao":lambda:rizoma(cwd,kind,args.rizoma.resolve(),auto_fix=False),
                              "nativo":lambda:native_claude(cwd,kind)}[arm]()
                    result["quality"] = score(cwd,kind,result.get("answer",""))
                    result["pass"] = result["ok"] and all(result["quality"].values())
                except Exception as e:
                    result = {"ok":False,"pass":False,"error":str(e)}
                diff = sp.run(["git","diff","--","."],cwd=cwd,capture_output=True,text=True,encoding="utf-8",errors="replace")
                result["diff"] = diff.stdout
                report.append(dict(round=round_+1,case=kind,arm=arm,**result))
                args.report.write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding="utf-8")
                print(f"{round_+1} {kind} {arm} passou={result['pass']} tempo={result.get('ms')}", flush=True)

if __name__ == "__main__":
    main()
