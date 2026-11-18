# Rizoma Desktop v0.0.3 — relatório de entrega (18/11/2026)

Instalado em `%LOCALAPPDATA%\Rizoma\desktop\Rizoma.exe` (`--status` responde `"rizoma":"0.0.3"`). O executável anterior está guardado como `Rizoma-v0.0.2.exe`. Os atalhos da área de trabalho e do menu Iniciar apontam para o executável novo; o app foi aberto pelo atalho.

Suíte: `cargo test --release --locked` → **108 passaram, 0 falharam, 4 ignorados** (os 4 manuais usam serviços reais: envio a um bot, criação de projeto num AI Memory isolado e duas sessões reais de CLI).

## Por tela

- **Início (harness agêntico)**: threads por projeto, conversa com Claude Code, Codex, OpenCode, Hermes ou qualquer bot do OpenBot; acesso “só leitura” ou “pode editar”; resposta ao vivo, passos, arquivos alterados, uso de tokens, diff (git) e Markdown. Bots recebem pela API local e o Rizoma acompanha a entrega até a resposta, avisando quando o bot espera uma pergunta ou aprovação. “Abrir no terminal”, “Copiar”, “Levar nota” e “Guardar no AI Memory” substituem a aba Passagens, que saiu. Sem thread aberta: assinaturas, próximas rotinas e esteiras.
- **Grafo · Ferramentas e modelos** (abre por padrão): clique numa ferramenta ou modelo abre o painel com plano, conta mascarada, uso, modelos e bots (modelo, esforço, runtime, rotinas, uso de 30 dias).
- **Grafo · Notas**: refeito. Mapa de pastas, todas as notas (layout de força com ilhas por pasta, zoom, arraste, rótulos sem sobreposição) e conexões de uma nota.
- **Acervo**: 8 mil notas por área, classe, tipo, tag e mês, com filtros e contagens, a partir do índice local do plugin. Nada no vault foi movido.
- **IAs locais**: só IAs de texto, com Abrir, Conversar e Detalhes; runtimes do OpenBot; assinaturas e uso.
- **Automações** (nova): números, mapa de esteiras entre bots, cadeias configuradas, rotinas por bot com filtros, workflows e rotinas de canal. Só leitura: a API local não permite ligar ou pausar rotinas.
- **Ao vivo**: vigia de arquivos de configuração, bancos e pastas de instalação a cada 1,5 s; releitura em até 2 s.

## Dado real e “sem dado”

Real, lido de fontes locais: plano Claude (Ultra · Max 20x) e uso da janela semanal; plano ChatGPT Plus e uso das janelas de 5 h e da semana; uso de 30 dias dos bots por runtime e modelo (estimativa do OpenBot a preço de tabela); sessões, tokens e custo do Hermes e do OpenCode; bots, rotinas, execuções, workflows e mensagens entre bots.

Sem dado: plano e uso de Grok/xAI, Antigravity/Gemini, DeepSeek e Copilot (não gravam em arquivo legível); janela de 5 h do Claude (o cache não traz). Nenhum arquivo de credencial é lido pelo app.

## Teammates

- **Sett Operações**: `inventario-operacoes.md` nesta pasta — mapa das tabelas do `openbot.db`, rotinas ativas e pausadas, nenhuma cadeia de rotina configurada, rotas da API local.
- **Sett Claude**: motor de sessões `src/sessions.rs` (adaptado do t3code, MIT). Integrado a partir da cópia de trabalho dele e verificado com uma sessão real do Claude Code. Relatório final dele pendente no momento desta entrega.

## Não testado de verdade

Envio a um bot pelo Início (só com servidor falso, para não escrever na conversa de um bot); sessões reais de Codex, OpenCode e Hermes pelo Início; acesso “pode editar” e diff numa pasta real; vigia ao vivo com mudança de configuração feita de propósito (só observado com o índice do vault e o OpenBot mudando sozinhos).

## Ficou no computador

`work\rizoma-sessions-tmp` (cópia de trabalho do Sett Claude, a apagar depois do relatório dele); a thread de demonstração no Início (`harness-threads.json`), que pode ser apagada com o botão direito.
