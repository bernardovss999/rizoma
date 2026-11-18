# Rizoma Desktop v0.0.5 — relatório de entrega (18/11/2026)

Instalado em `%LOCALAPPDATA%\Rizoma\desktop\Rizoma.exe` (`--status` responde `"rizoma":"0.0.5"`). A v0.0.4 ficou guardada como `Rizoma-v0.0.4.exe`. O app foi aberto pelo atalho da área de trabalho.

Suíte: `cargo test --release --locked` → **194 passaram, 0 falharam, 6 ignorados** (os ignorados usam serviços reais). Compilação sem avisos.

## O que mudou

- **Cinco abas**: Início, Memória, Modelos, Automações, Uso. Cabeçalho claro com as abas em pílulas, como nos mockups.
- **Início = T3 Code da Sett**: barra lateral de projetos e threads; conversa com bolha à direita e resposta em texto corrido; grupo "Trabalhou por… · N passos"; cartão de arquivos alterados; compositor com pílulas (destino, modelo e esforço, Conversar/Planejar, Só leitura/Pode editar); painel de diff; terminal embutido; paleta de comandos (Ctrl+K); atalhos do t3code.
- **Memória**: Acervo do Obsidian e AI Memory juntos, com uma busca só.
- **Modelos**: só ferramentas e modelos. O grafo de notas saiu.
- **Automações**: mapa de esteiras em duas colunas, com seleção de bot e painel para configurar (modelo, esforço, chat novo), criar rotina e ligar a outro bot.
- **Uso**: assinaturas no topo, bots, runtimes e ferramentas. O uso do ChatGPT / Codex vem da conta, na hora.

## Quem fez o quê

- **Sett Conteúdo**: os 5 mockups gerados com a geração de imagens do Codex (pasta `mockups`). A direção deles (barra lateral escura, conversa em papel, pílulas) guiou a interface.
- **Sett Claude**: a lógica portada do t3code em `src/t3/` (diff, linha do tempo, Markdown, modelos, atalhos e busca) e o esforço e o modo Planejar no motor de sessões, com os casos de teste do próprio t3code.
- **Sett Operações**: `operacoes-uso-e-config.md` — o método oficial para ler o uso do Codex sem gastar cota, o contrato da configuração de bots e o que a API local permite.
- **Sett (eu)**: a interface inteira, o terminal, os ícones, o mapa de esteiras, a Memória, a leitura do uso pela conta, a integração, os testes e a instalação. Um agente auxiliar levantou a especificação visual do t3code (`t3code-spec.md`).

## Testado de verdade

- Uma conversa real com o Claude Code pelo Início novo (só leitura, modo isolado): resposta com tabela e bloco de código, 2 passos, 7,3 s.
- A leitura do uso do Codex pela conta: 3% na janela de 5 h, igual à leitura independente do Sett Operações.
- O terminal: os testes rodam comandos reais do PowerShell (saída, erro, código de saída e parar).

## Não testado de verdade

- Aplicar modelo/esforço num bot, Chat novo, criar/editar/pausar/ligar rotina e Rodar agora: cada um muda bots e rotinas reais. Testados só com servidor falso e na montagem dos pedidos.
- Enviar a um bot pelo Início (escreveria na conversa de um bot).
- Conversas pelo Início com Codex, OpenCode e Hermes (o motor foi testado pelo Sett Claude com sessões reais; a tela, só com o Claude Code).
- "Pode editar" com diff de verdade: o painel de diff e o parser têm testes, mas nenhuma thread real editou arquivos numa pasta com git.
- Escolha de modelo e esforço numa sessão real (só a geração das flags tem teste).

## Limites conhecidos

- Uso do Claude: não há comando que force a atualização sem abrir sessão; o app mostra o cache e a hora dele.
- Limite do plano do Grok: o CLI não informa nesta versão.
- A API local do OpenBot não permite desligar Local scripts, renomear bot, mudar permissões nem apagar rotina.
- Do t3code não vieram: aprovação no meio do turno, fila de mensagens, worktrees, commit/PR pelo painel, anexos de imagem, menções e comandos de barra.
