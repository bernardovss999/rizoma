# Testes do Rizoma

A suíte do projeto usa `cargo test --release --locked`. Ela funciona sem chamadas a modelos. Os casos de uso real abaixo usam repositórios descartáveis e a assinatura ativa dos CLIs.

## Reproduzir a comparação

1. Fixe o caminho do mesmo Claude Code nos três fluxos. O runner lê `RIZOMA_BENCH_CLAUDE`. A medição em 18/11/2026 usou Claude Code 2.1.327, T3 Code 0.1.10 e Sonnet 5.5.
2. Suba um servidor T3 isolado com `t3 serve --base-dir <dados-de-teste> --mode desktop --host 127.0.0.1 --no-browser` em um sistema de arquivos que suporte hard links. Configure `userdata/settings.json` da instância isolada como no exemplo abaixo. A opção `RIZOMA_BENCH_T3_DEFAULT=1` faz o runner usar essa seleção. Confirme `effort_effective` no resultado.
3. Use uma pasta nova para cada execução. Rode `python tests/benchmark/run.py --rizoma <Rizoma.exe> --t3-data <dados-de-teste> --work <pasta-nova> --report <medicoes.json> --rounds 2`. A ordem alterna entre rodadas e todas as falhas ficam registradas.
4. Para medir só o aviso do verificador, acrescente `--arms rizoma,rizoma-controle --cases codigo`. Os dois braços usam exatamente o mesmo teste de aceitação.

```json
{
  "defaultModelSelection": {
    "instanceId": "claude-bench",
    "model": "claude-sonnet-5-5",
    "options": [{"id": "effort", "value": "low"}]
  },
  "providerInstances": {
    "claude-bench": {
      "driver": "claudeAgent",
      "enabled": true,
      "config": {
        "binaryPath": "C:/caminho/para/claude.exe",
        "launchArgs": "--setting-sources project,local --strict-mcp-config"
      }
    }
  }
}
```

## Testes adicionais

- `live_smoke.py` executa casos de autorização, recusa e orientação no Claude em um processo real.
- `codex.py` compara o app-server ao `codex exec` na mesma tarefa e no mesmo modelo.
- `cache_pause.py` retoma uma conversa logo após a resposta e após uma pausa de 315 s.
- `quota.py` usa `pywinpty` no Windows para a tarefa fixa no terminal. O relatório mantém a janela de cinco horas ausente quando ela não é informada pela conta.
- `response_gate.py` executa a resposta longa com o verificador ativo. O exemplo `verify_response.py` recebe pelo stdin a saída do turno, como um comando configurado em **Permissões → Configurar verificação**.

Consulte `--help` de cada script para os caminhos e opções. Os dados da comparação ficam no relatório e em `medicoes.json`.
