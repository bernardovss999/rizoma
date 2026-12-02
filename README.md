# Rizoma Desktop

Aplicativo nativo em Rust da Sett Company: um ambiente de agentes de código inspirado no T3 Code e portado para Rust, integrado à memória (Obsidian + AI Memory), aos modelos e ferramentas de IA do computador, às rotinas dos agentes e ao uso das assinaturas. O AI Memory de Fábio Akita roda localmente em `127.0.0.1:49376`. Esta instalação usa a versão **3.4.7**, consultada no GitHub em 17/11/2026. O pacote Windows foi verificado pelo SHA-256 publicado. [Release oficial](https://github.com/akitaonrails/ai-memory/releases/tag/v3.4.7)

## Versões

O Rizoma é nomeado por versão (`Rizoma vX.Y.Z`). A versão fica em `Cargo.toml` e aparece no título da janela, no rodapé e em `Rizoma.exe --status`. Cada versão nova ganha uma entrada aqui; o teste `historico_tem_a_versao_atual` falha se a versão do `Cargo.toml` não estiver neste histórico. Ao instalar, o executável anterior é guardado como `Rizoma-v<versão>.exe` na pasta do Rizoma.

### v0.2.7 — 02/12/2026

Várias IAs numa conversa só, criar rotina em dois campos e arrumação da conversa e da barra lateral.

Mudanças: o modo **Várias IAs** abre uma única conversa com as IAs marcadas como participantes; cada resposta leva o logo e o nome de quem falou, e quando uma IA termina o turno o Rizoma entrega a resposta à próxima (em sequência, nunca em paralelo; até 4 passagens por pedido; `@Codex` no começo direciona a mensagem; a resposta `[sem acréscimo]` encerra a cadeia; Parar interrompe tudo). **Criar rotina** agora pede só “O que fazer” e “Quando” (todo dia, dias úteis, toda semana, a cada X horas, só uma vez); agente, modelo, projeto, permissões e agenda detalhada ficam em “Opções avançadas”, com os mesmos padrões de antes. O item **Uso** da barra lateral abre um painel lateral, com “Ver detalhes” para a página completa. O seletor de projeto ganhou **Adicionar projeto…**. A barra “Turno anterior / Próximo turno” saiu da conversa (o atalho Alt+↑/↓ continua).

Correções: a fala da IA depois de uma ferramenta começa em parágrafo novo, em vez de grudar na anterior (Claude Code, Grok e Hermes; conversas já gravadas continuam como estavam); a linha “Parando…” só aparece depois de Parar de verdade e não volta numa pergunta nova; na barra lateral, o nome da IA e o título não passam por cima dos botões de fixar e arquivar, e o aviso de arquivada não sobrepõe o botão Desfazer.

Paridade com o T3 Code (referência `dcc96ebd`): links do terminal ignoram o realce `**` e abrem `arquivo, line N`; prévia de CSV reconhece `;` e ignora linhas em branco iniciais; `[^a]` em código recuado ou entre crases fica literal; o trecho da busca não corta emoji composto, bandeira nem acento combinado.

### v0.2.6 — 01/12/2026

Menos travamentos ao entrar na conversa e rolar.

Correções: a conversa grudada no fim não força mais um deslocamento infinito na rolagem (causa dos retângulos NaN e do pânico em `hit_test` do egui ao entrar na conversa, rolar até o fim ou usar “Rolar até o fim”); “Próximo turno”, “Turno anterior” e Alt+↑/↓ passam a lembrar o turno em foco (antes voltavam sempre ao primeiro pedido); uma tarefa em segundo plano que cai não deixa mais a janela de escolha e o worktree presos como ocupados, e o app mostra um aviso.

### v0.2.5 — 28/11/2026

Sem projeto, imagens pela área de transferência e direção do agente por mensagem.

Correções: a conversa criada com “Sem projeto” deixa de ser gravada no projeto anterior e aparece como “Sem projeto”; Ctrl+V volta a anexar imagem (o egui-winit não entrega o apertar do Ctrl+V, então o app passa a reconhecer o soltar da tecla), inclusive capturas em bitmap BI_BITFIELDS ou grandes; Ctrl+C com o ponteiro sobre uma imagem, ou “Copiar imagem” no botão direito, copia a imagem.

Mudança: com o agente trabalhando, Enter agora direciona o turno em andamento e Ctrl+Enter põe a mensagem na fila (antes era o contrário). Mensagem com anexo, `/comando`, provedor sem canal de orientação ou orientação ainda sem confirmação continuam indo para a fila.

### v0.2.4 — 28/11/2026

O Rizoma volta a responder no modo Criar quando a pasta é grande ou está no Google Drive.

Correções: o ponto de restauração passa a guardar o índice do último ponto fora da pasta, e o `git add` só relê os arquivos que mudaram (antes relia a pasta inteira a cada mensagem; no vault do Drive, 8.823 arquivos fora do git, e o turno não começava); o turno espera o ponto no máximo 10 s e, depois disso, começa sem ele e avisa na conversa; a conferência do fim do turno usa o mesmo índice; dois pontos na mesma pasta não leem o Drive ao mesmo tempo.

### v0.2.3 — 26/11/2026

Correção do envio de pedidos (Perguntar a várias IAs e modo Criar) e do rascunho na barra lateral.

Correções: a mensagem é gravada antes do git, e a segunda conversa de Várias IAs não fica mais vazia no disco; o git do ponto de restauração tem prazo, não segura os turnos de outras conversas e, quando falha, a conversa avisa; os ganchos do Codex que seguram o turno, as falhas deles e os avisos do CLI aparecem na conversa; a abertura do processo do agente tem prazo de 45 s; Parar durante o git ou a abertura impede o turno de começar; falha do executor mostra a causa e um fim de turno maior que 64 KB é reconhecido; em Várias IAs os anexos vão para todos os agentes, um `/comando` roda uma vez, a leitura do `t3.json` não apaga a escolha e “Continuar com esta” para os agentes arquivados; a worktree de um projeto não entra na conversa de outro; número digitado num campo de texto não marca opção de pergunta; a lista de habilidades é lida fora da janela; o rascunho longo não vaza da barra lateral; o Commit do painel não falha mais com `index.lock: File exists` quando o app lê o Git da pasta ao mesmo tempo.

### v0.2.2 — 26/11/2026

Interface redesenhada em preto, branco e cinza, no desenho do vídeo de apresentação, e correção de bugs na fila de mensagens, no ditado, nas rotinas, no terminal e na busca.

Interface: cartões escuros com brilho no canto, botões, chips, selos e segmentados em pílula com o escolhido em branco, estado indicado pela forma e logos dos provedores em cinza; barra superior com a navegação em pílula deslizante; novo compositor, pílula de ditado e cartão de Várias IAs; passos do agente, painel de diff com abas por arquivo e caixa Visto, terminal e paleta (com busca na memória) no mesmo desenho; Uso com limites em barras finas e gráfico de linha; rotina em cartão com escolha do gatilho e calendário de execuções; Pull requests, Issues e Memória refeitos; Configurações com interruptores e lista de provedores; avisos em pílula branca.

Correções: a edição de uma mensagem da fila segue a mensagem, sem gravar em outra nem travar a fila; Alt+↑ e Ctrl+Shift+Enter não apagam o rascunho, os anexos nem a mensagem que não foi enviada; o campo de grafias erradas do ditado aceita espaço e vírgula; o trecho da busca na barra lateral contém o termo; erro de leitura não apaga as rotinas; abrir uma segunda janela não marca como perdidas as execuções em andamento; o cron preserva a regra do dia e encontra a próxima execução em 29 de fevereiro; o terminal responde uma vez à consulta de cursor; a redação de segredos cobre valor com aspa não fechada; a faixa de escopos do diff cabe no painel.

### v0.2.1 — 25/11/2026

Interface unificada em todas as telas, motor próprio de rotinas em Rust e correção de Pull requests e Issues.

Interface: barra superior de 48 px com trilha de navegação, seletores segmentados e ações rápidas em todas as páginas; página de Uso reorganizada em três visões (Custo, Tokens e Limites em linhas densas, incluindo Grok); Bots e automações com lista de rotinas à esquerda e painel de detalhes e histórico de execuções à direita; Agentes em lista compacta; Memória com busca direta e lista enxuta de recentes; Início simplificado sem setas de navegação e sem cartões extras; gravuras posicionadas apenas no espaço livre ao fim da página; rodapé limpo; contas do Claude centralizadas em Configurações › Provedores.

Rotinas: novo motor próprio em Rust (`src/rotinas/`, persistência em `rotinas.json` e migração automática da `agenda.json` sem apagar o arquivo original), com remoção completa do módulo legado de automações.

Correções: Pull requests e Issues passam a ter telas próprias na área principal e funcionam corretamente sem redirecionar para automações.

### v0.2.0 — 25/11/2026

Versão de consolidação e estabilidade, focada no funcionamento de ponta a ponta a partir de uma revisão estrutural do código (`REVISAO-2026-11-24.md`).

Núcleo: o turno ao vivo não é mais cortado depois de 1000 linhas (o limite do buffer agora solta cada linha entregue). Cada turno tem pasta própria, e reenviar não mostra a resposta antiga. Parar manda o interrupt do Claude e o `turn/interrupt` do Codex, e só mata o processo depois de 3 s. Os CLIs ficam num Job Object do Windows e não sobram órfãos. O fim do turno tem prazo. Pedidos de aprovação de subagente e de MCP não recebem mais erro automático. O git mostra nomes com acento, e git e gh têm prazo. As gravações em JSON são atômicas de verdade, a agenda não se apaga com arquivo corrompido e as worktrees saem do Google Drive.

Interface: nada de leitura de disco no meio do quadro (paleta, painel de arquivos, scripts e visualizador carregam em segundo plano), a conversa não é mais copiada a cada quadro, a busca da barra lateral fica em cache, o diff é virtualizado, o rascunho grava com atraso e o Markdown do streaming é incremental. O estado de interface sai de `<projeto>/.rizoma` e vai para a pasta de dados do app. Editar um pedido valida antes de apagar.

Limpeza: saíram ~46 mil linhas de código portado que o app nunca chamava (`src/contratos`, `src/servico`, `src/provedores`), com os testes que só cobriam esse código. O compilador volta a apontar código morto.

Visual: as gravuras não parecem mais recortadas (a figura que encosta na borda se desfaz no papel). A gravura de cada página virou um fundo grande e suave, no lugar da caixinha ao lado do título. Na abertura, a oficina e a nuvem ficam inteiras na janela.

Instalação: o `Rizoma.exe` e os atalhos passam a abrir a versão nova. Até a v0.1.9, o instalador deixava o `Rizoma.exe` de 20/11 no lugar, e quem abria o app via a versão antiga.

### v0.1.9 — 24/11/2026

Automações e abertura refinadas, com recursos portados para Rust em quatro frentes de integração.

Automações completas (103 itens): tarefas agendadas por intervalo, agenda e cron, estado e histórico das execuções, fila de uma ocorrência, seção Automações nos detalhes da conversa, linhas compactas na linha do tempo, editor e lista, paleta de comandos, e a seta para cima do compositor pulando mensagens de automação. Automações por webhook ficam fora (exigem servidor).

Abertura: fluida, sempre exibida ao iniciar e sem atalho para pular; o Início não mostra nada da abertura; a logo é o ícone fixo da janela, da barra de tarefas e do executável, sem configuração que a troque.

Evolução da base em Rust com pendências da v0.1.8 resolvidas.

### v0.1.8 — 23/11/2026

Expansão de conversa, módulos de domínio em Rust e painéis de trabalho.

Conversa: o botão "Rolar até o fim" mostra o que espera no fim ("Aguardando N subagentes · N na fila").

Contratos: lógica portada para Rust em `src/contratos`, com teste por item: diff das chamadas de ferramenta que mudam arquivo, carregar o conteúdo para expandir o diff (recusando conteúdo que mudou), foco entre áreas do workspace, registros de contexto do compositor, links de PR, painéis proativos e resumo de ferramentas. Corrigido: falha do `reg.exe` deixava de ser tomada como "chave ausente".

Painéis: PRs (lista e detalhe), arquivos com visualizador, metadados, edição e arrastar como menção, prévia em aba, diff com comentário por linha, terminal com dividir, limpar e link na prévia, aba Scripts com os scripts do `t3.json`, ordem manual da barra lateral por arraste, menu da conversa, atalhos padrão, F6/Shift+F6 entre áreas, fechar e redimensionar o painel, fila de ajustes e região viva. Corrigido: a aba Scripts não duplica mais os scripts do `t3.json`.

Não testado em hardware: microfone/ditado físico, segundo monitor e leitor de tela real.

### v0.1.7 — 22/11/2026

O motor de sessões passa a rodar em Rust dentro do app, sem HTTP: fila de turnos, regras de sessão, modos, agenda, compactação, gitignore, `.ignore` na lista de arquivos e teto do buffer ao vivo. Desfazer arquivos numa worktree compartilhada é recusado. Um turno cortado deixa a continuação na fila, no máximo três vezes, e só segue quando a pessoa retoma.

Configurações organizadas por seções: navegação, provedores, modelos, tema importado do VS Code, notificações e uso. A paleta padrão continua preto, branco e cinza.

O compositor aceita documentos e imagens arrastados para a janela ou colados com Ctrl+V (arquivo do Explorer, caminho ou imagem da área de transferência). A miniatura mostra nome e tipo, o limite estourado avisa em português, e cada conversa guarda o próprio rascunho. Soltar um arquivo numa conversa da barra deixa o anexo esperando até essa conversa abrir.

Ditado por voz integrado (pílula de gravação com tempo e onda, prévia ao vivo, atalho com modos, ditar e enviar, assistente do primeiro uso, ordem e teste de microfone, dicionário e limpeza local), captura do microfone nativa do Windows e motor local que fica carregado entre ditados. Interface só em preto, branco e cinza, fonte Inter e gravuras inteiras, sem corte.

Conversa com formatação completa: realce de código, alertas, tabelas, busca na conversa, `<details>`, notas de rodapé, âncoras e chips de imagem e menção.

Na conversa, o passo de comando mostra o `$`, o realce e a saída. O passo que falha fica em vermelho, com os ícones de pull request, navegador, aparelho, computador, código, tarefa e raio. O limite de uso diz o horário. A edição mostra o diff daquele arquivo. O plano proposto vira um cartão (expandir, copiar, baixar, salvar, implementar). O subagente ganha uma dica com o estado e o tempo. A compactação mostra os tokens de antes e de depois. A aprovação pendente entra na linha do tempo, com "Sempre nesta sessão". A verificação aparece como selo na resposta.

Navegação entre threads e aprovações: abrir a conversa pai e a do subagente, aprovação da thread filha, trabalho em segundo plano, linha de setup da worktree, imagens vistas, quadro de página HTML e de app MCP, e a linha de evento (nascimento de subagente, passagem de contexto, troca de modelo e de conta, falha).

A conversa passa a mostrar o estado do turno: Stop sem resposta com forçar parada, branch que mudou, limite de uso com retomada e soneca, pergunta pendente, marca de visita, anúncio de atividade, dobra dos turnos antigos, minimapa e realce da busca.

Melhorias na linha do tempo e renderização: na conversa, o caminho dentro de código inline vira um chip com linha e coluna, o link mostra o host, outra conversa abre pelo esquema `t3-thread`, `<br>` e `<kbd>` aparecem como quebra e tecla, os títulos h4–h6 têm tamanho e id próprios, a cerca mostra o selo da linguagem e o título, um flowchart mermaid simples vira diagrama, a página HTML abre num quadro, a imagem amplia com zoom, o vídeo vira cartão e o cartão de arquivos usa o rótulo `+1.2k`.

Aprimoramentos na conversa: markdown com código, tabelas, alertas, detalhes, notas e imagens; busca na conversa; parágrafo que flui e seleciona por cima dos estilos; fade no topo da lista e folga para o compositor; detalhe de cache e raciocínio no hover da meta do turno; atalhos 1–9 na pergunta do agente; matriz, somatório, texto da direita para a esquerda, código por recuo de 4 espaços e cartão de vídeo.

Conversa: markdown da resposta, busca na conversa, citação de trecho, rótulo de origem na bolha, steer, envio otimista e anexos do pedido.

Parte da v0.1.6. Agenda com cron simples, tarefa por projeto e sessão nova, quadro local de issues (URL do Linear sem a API) e validação dos contratos de protocolo: atalhos, modelos, tabela de ids, git, pasta, preview, terminal e ambiente.

### v0.1.6 — 21/11/2026

O app inteiro vira a página assentada da abertura, contando uma história em capítulos: cada tela é uma folha editorial (papel com grão, título em Rizoma Serifa com o capítulo em itálico na cor de gravura, pílula de ação, faixa de gravura na base e legenda do capítulo no rodapé). Sete gravuras novas em preto e branco (rede, olhos, mãos, portal, escada, oficina e nuvens) entram em estados vazios e cabeçalhos, com o duotone feito no código. As cores passam a vir dos papéis do tema. Motor de movimento próprio (mola com passada, rolagem inercial estilo Lenis, gavetas, virada de página, aperto de botão, orbe vivo) e chave Reduzir movimento em Configurações › Aparência; o app parado volta a gastar quase nada de CPU. Logo nova do Rizoma na janela, na barra de tarefas e na abertura. O carregador de imagens da abertura passa a respeitar o limite de textura da GPU.

### v0.1.5 — 21/11/2026

Logo nova (R branco no quadrado preto), paleta da Sett com estados de interface consistentes, medidas das telas padronizadas e abertura animada de 10,5 s em preto e branco, sem duotone, que abre o Início sozinha.

### v0.1.4 — 20/11/2026

Rodada 5 (07:05–08:30), dois Opus 5.5 (extra no compositor, médio nos painéis), pedidos do Bernardo com capturas em `rizoma-loop5/referencias/`.

1. **Compositor unificado:** agente, modelo, conta do Claude, modo e acesso com ícone e nome; menus com grupos e visto; encolhe por etapas só em janela estreita.
2. **Ícones Lucide** (licença ISC em `LICENSE-LUCIDE`), clipe de papel no anexo, marcas do Claude e da OpenAI sem a caixa branca.
3. **Ditado com transcrição ao vivo:** o texto provisório aparece em cinza enquanto a pessoa fala e é confirmado ao parar.
4. **MCPs do Claude ligados sozinhos** em todo turno, também nas contas extras, com os nomes ativos no menu (sem segredos na tela).
5. **Seletores de projeto e pasta** sem repetidos, sem pastas de sistema e temporárias, nome curto com caminho em cinza, recentes primeiro e busca.
6. **Bots e automações** refeito: estado no topo, automações do Rizoma, rotinas dos bots com Rodar, Pausar e Editar por linha; números e mapa recolhidos.
7. **Contas do Claude** em lista com a ativa marcada, troca em um clique, adicionar em 3 passos, remover com confirmação; barra do Claude Desktop corrigida.
8. **Histórico de uso** em três blocos iguais (Claude, Codex, Grok), tabela por modelo com nomes amigáveis e números em pt-BR.

### v0.1.3 — 20/11/2026

Rodada 4 (19/11 22:40 – 20/11 00:40), em ramos próprios: dois Opus 5.5 médios (voz e tema; automações) e dois Sonnet médios (refatoração e depuração do núcleo e da interface). Fila e diários em `rizoma-loop4/`.

1. **Tema escuro como padrão**, com migração única de quem tinha o claro gravado pelo padrão antigo; barra lateral e terminal em cinza neutro, textos sobre menta, pílulas, paleta e dicas de campo legíveis no escuro.
2. **Voz local:** Configurações › Voz com catálogo de modelos Whisper (tiny a large-v3, small recomendado), baixar com progresso e cancelar, apagar, modelo ativo, idioma e diagnóstico do que falta; o ditado procura o Python que tem o faster-whisper.
3. **Microfone na barra do chat:** gravar, parar e inserir, com tempo, transcrevendo e erro; sem modelo, abre a seção Voz.
4. **Automações do Rizoma:** lista única com próxima e última execução, executar agora, pausar, duplicar, histórico das últimas 25 execuções, modelos prontos, formulário com prévia da próxima execução e recuperação de execuções perdidas.
5. **Refatoração da interface:** `desktop.rs`, `t3.rs` e `agentico.rs` divididos em módulos; modo de captura de tela com prazo e sem pânico; cartões da mesma linha com altura igual.
6. **Depuração do núcleo:** o turno do Grok só termina depois de o processo ser encerrado; `kill_tree` com prazo; PR grande não trava o Git; CLI órfão quando o log falha; saída sem quebra de linha limitada no terminal; testes de tempo estabilizados.

### v0.1.2 — 19/11/2026

Rodada de portabilidade da base para Rust (16:35–20:00), adaptada à arquitetura **self-host** do Rizoma (sem servidor HTTP nem porta separada). Equipe em ramos próprios: Opus (coordenação), Opus 5.5 médio (bifurcação da conversa), Opus 5.5 médio de design, quatro Sonnet médios, dois Grok 4.7 baixos e três GPT-6 Luna no máximo.

1. **Orquestração por eventos** (`src/orquestracao/`): comando → evento → projeção, log local `harness-threads.eventos.jsonl`, migração automática do JSON da v0.1.1.
2. **Várias IAs:** subagentes do Claude e do Codex como cartões na timeline (com os passos de cada um); "Várias IAs" manda o mesmo pedido a 2–3 agentes, com abas e "Continuar com esta".
3. **Editar daqui:** editar um pedido anterior e refazer dali (a pasta volta pelo ponto de restauração).
4. **Timeline virtualizada** e **diff** lido fora da janela, com totais memorizados.
5. **Barra lateral** (`barra_lateral.rs`): estados da thread, filtro, ordenação, fixar/arquivar no hover; duplo clique renomeia; sem idades absurdas.
6. **Configurações:** tema claro/escuro/sistema, padrões, preços personalizados, modelos escondidos, notificações do Windows, provedores (versão, login, caminho) e destino padrão.
7. **Visual refinado:** sem heróis com ondas, títulos de marketing e pílulas; interface densa e neutra.
8. **Markdown:** fórmulas, links clicáveis, lista compacta e cores legíveis no tema escuro.
9. **Terminal de verdade:** ConPTY, cores ANSI, redimensionar, Ctrl+C, abas e escolha de shell.
10. **Perguntas do agente com anexos**, **ditado por voz local** (ffmpeg + faster-whisper, Ctrl+Shift+D), **captura de janela**, **F2** e **Shift+F10**.
11. **Provedores e controle de código:** tradução de eventos do OpenCode e do Cursor; GitLab, Bitbucket, Azure DevOps e Forgejo (remotos, links, PR pelos CLIs).
12. **Contratos de domínio** (`src/contratos/`) e **importação de conversas** (SQLite, com anexos e aviso de sessões ativas; `--importar-t3`).
13. **Uso do Grok** na página Uso.

### v0.1.1 — 19/11/2026

Rodada de 1h30 pedida pelo Bernardo, com nove agentes em ramos próprios: Opus (coordenação e integração), Opus 5.5 médio, cinco Sonnet médios, dois Haiku altos (auditorias só de leitura), Grok 4.7 baixo e GPT-6.2 Sol baixo. Fila em `rizoma-loop2/BACKLOG.md`. Às 10:51 o antivírus do Windows (MsMpEng) caiu e todo PowerShell novo passou a travar ao abrir, até o Windows reiniciar às 11:21; os agentes passaram a compilar pelo Git Bash.

1. **Queda corrigida:** `println!` com a saída fechada entrava em pânico (`falhas.log` de 19/11 10:15). A saída agora é escrita sem pânico (`say_to`).
2. **Padrões que valem em todo o Rizoma** (`padroes.json`): conversa nova em **Criar**, **Acesso total** e esforço **Médio**, com um modelo de verdade (sem "Padrão do CLI"). A última escolha de modo, acesso, esforço, conta e modelo (por CLI) vira o padrão e continua depois de fechar e abrir.
3. **Conta do Claude com o plano:** "Claude Max" em vez de "Claude Code · Padrão". Sem resposta do `claude auth status`, o plano vem de `.credentials.json` (só `subscriptionType`, nunca o token).
4. **Conversa compacta:** cabeçalho numa linha, com os botões que não cabem no menu "…"; seletores do compositor viram ícones quando falta espaço; a linha "Conversa passada de X para Y" quebra; o terminal sempre deixa espaço para o cabeçalho e o compositor; Markdown das respostas em cache (não é relido a cada quadro).
5. **Renomear thread e projeto:** "Renomear" no menu da thread e do projeto, edição no lugar, Enter grava, Esc cancela (`projetos-nomes.json`).
6. **Aba "Bots e automações":** Modelos e Automações viraram uma aba só. Novo assistente de rotina em 3 passos (bot e pedido, quando, conferir com a próxima execução). Tabela de rotinas e botões sem cortes; a onda do cabeçalho não cobre o título.
7. **Limites no padrão do Claude:** "% usado", barra que enche com o uso, "Redefine em …"; o rótulo não fica sobre a barra. Cartões de custo do Uso em grade, sem estourar a janela.
8. **Memória (Obsidian + AI Memory) redesenhada:** uma busca para as duas fontes, resultados com selo da fonte, nota aberta ao lado com "Anexar à conversa", cartão por fonte explicando o estado e "Como usar". Busca por significado com o Ollama (`nomic-embed-text`) quando existir, somada ao BM25 por RRF; sem Ollama, BM25.
9. **Recursos de fluxo e terminal:** diff por commit e links de commit, terminal com abas (shell persistente), F6 entre áreas e setas na lista de threads, thread sem projeto (Ctrl+Alt+N), conversão de fórmulas (ainda não ligada ao Markdown).
10. **Grok CLI conectado:** login, plano, modelos do cache e uso das sessões; o turno fecha quando o CLI manda `end` (com teto de 24 voltas).
11. **Estabilidade:** rodapé com aviso de queda elidido, "Abrir log" e "Dispensar"; a página Uso não lê mais as configurações das CLIs nem refaz a matriz a cada quadro; a gravação das threads serializa fora da janela; o painel de agendamentos só relê o arquivo quando ele muda.

### v0.1.0 — 19/11/2026

Feita num loop de automelhora de 1 hora com cinco agentes, cada um no seu ramo, integrados e testados juntos: Opus (coordenação), três Sonnet médios, Grok 4.7 baixo e GPT-6.2 Sol baixo.

1. **Sem travar a janela.** Em 19/11 às 08:40 o Windows fechou o Rizoma v0.0.12 por "parar de responder" (AppHang), com a conversa numa pasta do Google Drive.
   - **Vigia** (`vigia.rs`): cada quadro avisa o início e o fim, e cada etapa diz o nome. Quadro parado por mais de 2 s grava em `travamentos.log` a etapa em curso e, depois, quanto durou.
   - **Pânico:** vai para `falhas.log`, com o backtrace, também no executor de turnos. Na abertura seguinte, o rodapé avisa que o Rizoma travou ou caiu e onde está o registro.
   - **Auditoria:** 17 pontos que liam o Drive, rodavam git ou abriam processos na thread da janela foram para segundo plano (`desktop/segundo_plano.rs`):
     - a nota anexada, com aviso aos 4 s e desistência aos 30 s;
     - o checkpoint e o worktree do git;
     - a abertura dos CLIs e do terminal;
     - os diálogos de arquivo e pasta;
     - o desfazer turno;
     - o catálogo de CLIs;
     - a conferência de pastas;
     - a busca por relevância, que era recalculada a cada quadro.

     Os testes de clique com disco lento falham se um quadro passar de 700 ms.
   - **O que não ficou provado:** a causa exata do travamento das 08:40. O vigia grava a etapa se acontecer de novo.
2. **Sem Haiku: tudo por código.** Pedido do Bernardo. Título da conversa, mensagem de commit, título e texto do PR, resumo para a memória e guia de revisão agora saem de funções determinísticas em `textgen.rs`, sem gastar cota. A passagem de conversa já era seleção, não resumo.
3. **Conversas como no T3:**
   - bifurcar a partir de uma mensagem;
   - fixar e arquivar na lista lateral;
   - atalhos configuráveis (janela **Atalhos de teclado**, `atalhos.json`);
   - **Citar** uma resposta no compositor;
   - rascunhos com Ctrl+S;
   - seta para cima repete o último pedido;
   - colar 32 KiB ou mais vira anexo, e pedido acima de 120 mil caracteres é recusado com aviso;
   - link de prompt `rizoma://novo?prompt=…`, que vira rascunho e nunca envia;
   - ocultar chamadas de ferramenta (Tudo, Só falhas, Nada, Zen);
   - **Diagnosticar um problema**;
   - página de boas-vindas;
   - Ctrl+U abre o Uso;
   - shell do terminal por `RIZOMA_TERMINAL_SHELL`, com 5.000 linhas guardadas;
   - bloco HTML **Abrir no navegador**.
4. **Grok como agente de código** (`grok -p … --output-format streaming-json`, Grok 4.7), conferido com a saída real do Grok Build 1.0.89. Cursor CLI e Gemini CLI aparecem no seletor quando instalados e, quando faltam, como "não instalado".
5. **Revisão do PR no app**, no painel **Commit e PR**: revisões e comentários presos ao código, **Aprovar**, **Integrar** (squash, com segundo clique de confirmação) e **Pedir ao agente** que resolva os comentários. O pedido ao agente é montado por código, e os comentários vão como dados de terceiros.
6. **Pedidos agendados** (painel **Automações** da conversa): horário diário, dias úteis ou a cada N minutos.
   - **Com o app aberto:** uma thread confere a cada 20 s e dispara pelo caminho normal.
   - **Com o app fechado:** a opção **Rodar também com o app fechado** registra uma tarefa no Agendador do Windows (pasta `Rizoma\`), que chama `Rizoma.exe --agendado <id>` e abre o Rizoma minimizado.
   - **Horário perdido:** roda se o app abrir em até 12 h.
   - **Sobre o OpenBot:** a API local dele não cria rotinas, por isso o agendamento é do próprio Rizoma.
7. **Prévia interativa:** **Abrir interativa** abre o site em três janelas do Edge (celular, tablet e desktop), lado a lado.
8. **Registro de atividades:** cada conversa concluída vai para `atividades.jsonl`, e a página Uso mostra os dias recentes.
9. **Busca por significado (início):** detecta o Ollama com `nomic-embed-text` e mostra o que a busca está usando. Sem o Ollama, segue o BM25. Ainda não grava os vetores.
10. **Conferido nesta versão:**
    - **Aviso do Windows:** o sistema aceitou e mostrou o aviso do executor (notificador habilitado).
    - **CI:** os grupos reais do `gh pr checks` (`pass`, `skipping`) e o log de uma execução reprovada do t3code foram lidos.
    - **Grok:** a fixture escrita à mão foi trocada pela saída real.

### v0.0.12 — 18/11/2026

1. **Passar a conversa para outro agente.** Numa conversa aberta, o seletor de destino agora tem **Passar a conversa para…** (Claude Code, Codex, OpenCode, Hermes ou um agente do Rizoma).
   - A próxima mensagem leva o pedido original e as mensagens recentes, até 16 mil bytes, em ordem e com quem disse cada uma, incluindo turnos que falharam, arquivos alterados e as últimas ações. É o "portable handoff" do t3code: uma seleção, não um resumo.
   - A sessão do provedor anterior não é retomada; modelo e esforço voltam ao padrão do novo destino.
   - Serve, por exemplo, para seguir no Codex quando a janela do Claude acabar.
2. **Turnos que continuam com o app fechado.** Cada turno roda num executor próprio, fora da janela (`Rizoma.exe --turno <pasta>`, em `turnos\`).
   - O app só acompanha o arquivo de eventos; aprovar, orientar e parar vão por um arquivo de controle.
   - Ao abrir de novo, o Rizoma reencontra o turno e o reproduz desde o começo.
   - Com o app fechado, o executor manda um aviso do Windows quando o turno termina ou pede aprovação.
   - Provado com o Claude real: o lançador saiu em menos de 0,7 s e o executor terminou sozinho 2 s depois.
   - `RIZOMA_SEM_EXECUTOR=1` volta a rodar dentro do app.
   - O pré-aquecimento da v0.0.10 saiu: não deu ganho mensurável na tarefa inteira e não combina com o executor separado.
3. **Busca por relevância no segundo cérebro.** É um índice BM25 das notas do Obsidian e das páginas do AI Memory:
   - ignora acentos e palavras comuns e usa um radical simples do português;
   - não exige que todas as palavras apareçam.

   O vault vem do índice local do plugin (`knowledge\index.sqlite`), sem abrir as notas no Google Drive: 8.072 notas em 3,2 s na primeira vez e 0,43 s com o cache. Na **Memória**, a busca ganha o cartão **Por relevância**. No **compositor**, aparecem até 3 **notas relacionadas** ao que você escreve, e um clique anexa a nota como contexto. Não é busca por significado: este computador não tem modelo de embeddings local (sem Ollama; o AI Memory está com `embedding_provider = "none"`). `RIZOMA_SEM_INDICE=1` desliga.
4. **Guardar o resultado na memória.**
   - **Quando aparece:** depois de um turno que mudou arquivos ou passou na verificação, surge **Guardar o resultado desta conversa na memória do projeto?**. Também há o botão **Guardar** no cabeçalho.
   - **O resumo:** o Haiku escreve título, tipo (decisão, fato, regra ou cuidado) e corpo. Você revisa e edita.
   - **Onde grava:** no AI Memory do projeto e, se marcar, também no Obsidian.
   - **O que nunca faz:** gravar sem o seu clique.
5. **Configuração por projeto** (**Configurar este projeto…**, no seletor de projeto da conversa nova):
   - instruções fixas para o agente, que valem em todo turno das conversas do projeto;
   - verificação padrão;
   - destino, modelo, esforço, conta do Claude e MCP;
   - pasta de trabalho e endereço da prévia.

   A configuração fica em `projetos-config.json`.
6. **Prévia do site** (botão **Prévia** no cabeçalho). O site da pasta (`index.html`, `dist`, `public`…) ou o endereço do projeto é capturado em celular (390×844), tablet (820×1180) e desktop (1440×900) pelo Edge sem janela, com perfil próprio. **Anexar ao próximo pedido** manda as três imagens para o agente ver o layout. A captura real das três imagens levou 3,9 s.
7. **GitHub depois do PR** (no painel **Commit e PR**):
   - **Acompanhar o PR:** confere a CI a cada 2 minutos, avisa na conversa quando falha (uma vez por checagem) ou passa, e para quando o PR é integrado ou fechado. Com **pedir a correção ao agente sozinho**, a falha vira um turno com o nome das checagens e o fim do log (`gh run view --log-failed`), sem push automático.
   - **Issues abertas:** **Trabalhar nesta** abre uma conversa nova com a issue no compositor.
   - **Guia de revisão:** o Haiku lê o diff e monta paradas em ordem de leitura, com os pontos que pedem a sua decisão (prompt adaptado do t3code).
- **Testes:** 305 passam. Os testes de clique cobrem a troca de provedor, as notas relacionadas, a sugestão de guardar, a configuração do projeto e a prévia sem `index.html`. Um desses testes pegou o seletor de destino travado numa conversa aberta, antes da entrega.

### v0.0.11 — 18/11/2026

- **Tamanho da resposta conferido.** Quando o pedido traz uma faixa de palavras, o Rizoma confere a resposta ao fim do turno, sem chamar modelo. Valem formatos como "450 a 750 palavras", "entre 300 e 500", "no máximo 200", "pelo menos 800" e "between 300 and 500 words".
  - A régua é a mesma dos testes de aceitação.
  - Resposta fora da faixa vira **Tamanho fora do pedido** e recebe uma autocorreção com a contagem real e um alvo ("tem 798; reescreva com cerca de 600").
  - O turno de correção herda a faixa do pedido original.
  - Sem faixa no pedido, nada muda e nada é gasto.
  - O pedido também ganha um aviso curto, com a faixa e um alvo no centro dela. Assim o modelo acerta de primeira, e a correção vira exceção.
  - Na resposta longa do benchmark, 4 rodadas por versão:

    | Versão | Aprovadas | Mediana | Custo |
    |---|---|---|---|
    | Só com a conferência | 4/4, 3 delas reescritas | ~48 s | ~US$ 0,18 |
    | Com o aviso | 4/4, 1 reescrita | 15,6 s | US$ 0,051 |
    | Claude Code nativo | 1/4 | 18,6 s | US$ 0,055 |
- Os testes de commit não deixam mais pastas no temp. O app ainda rodava `git` na pasta, e a remoção falhava com "arquivo em uso"; agora a limpeza espera e confere.
- O resultado da resposta longa contra o Claude nativo fica em `../Benchmark-Rizoma-v0.0.11.md`.

### v0.0.10 — 18/11/2026

- **Títulos por IA.** Depois do primeiro pedido, o Haiku dá um título curto à conversa, com o prompt de título do t3code. A chamada é mais enxuta que a do t3code: sem ferramentas, sem hooks, sem MCP, sem gravar sessão, com prompt de sistema curto e esforço baixo, numa pasta vazia. Medido em 18/11/2026: US$ 0,0001 e 1,4 s com cache, contra US$ 0,0027 e 3,3 s no formato do t3code. Se a pessoa já renomeou a conversa, o título dela fica. `RIZOMA_SEM_TITULO_IA=1` desliga.
- **Commit e PR pelo painel** (botão no cabeçalho da conversa). Lista as alterações; o Haiku escreve a mensagem de commit e o título e a descrição do PR (prompts do t3code). Os botões são: Commit, Commit e push, Criar ramo (quando a conversa está no ramo principal) e Abrir o PR (`gh pr create`). Usa o `git` e o `gh` deste computador, com a identidade e os hooks da pessoa. Nada é enviado sem clique.
- **Histórico de uso em matriz** (aba Uso; resumo de 7 dias na gaveta Uso do Início). Lê as transcrições do Claude Code de todas as contas e do Codex, de forma incremental: 3,3 GB em 8,3 s na primeira leitura; depois, só o que cresceu. Mostra:
  - modelo × conta, máquina, períodos de 24 h, 7, 30 e 90 dias;
  - por entrada: headless `claude -p`, TUI, Desktop, OpenBot, Codex;
  - entrada nova, cache lido e gravado, saída e raciocínio, economia do cache e custo por milhão;
  - barras por dia.

  Os preços vêm do LiteLLM (como no t3code); modelo sem preço é mostrado como tal. Para juntar várias máquinas, aponte todas para a mesma pasta sincronizada em **Pasta dos resumos por máquina**. `Rizoma.exe --uso [dias]` imprime o mesmo resumo.
- **Gastar menos no Claude.** As medições foram feitas com o Sonnet 5.5 em 18/11/2026:
  - Todo turno leva `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`, a variável documentada que desliga a chamada auxiliar ao Haiku feita a cada execução (917 tokens por turno, medido) e a telemetria.
  - **Modo enxuto** (padrão nas conversas novas): o Claude não carrega os servidores MCP do usuário. Numa tarefa curta, custou US$ 0,043 e 4,4 s, contra US$ 0,072–0,081 e 6,5–16 s com os MCP. Para usar ferramentas MCP, ligue em **Permissões → Carregar os MCP do Claude**.
- **Claude pré-aquecido.** Enquanto você digita numa conversa do Claude, o Rizoma abre o processo com os mesmos argumentos do envio. Os resultados medidos:
  - Numa pergunta curta, a mediana do primeiro texto caiu de ~3,9 s para ~3,2 s.
  - Na tarefa de código inteira (A/B com 4 rodadas), a diferença ficou dentro do ruído: 15,9 s contra 15,3 s sem pré-aquecer.

  O processo parado não chama o modelo e fecha em 5 min, ao trocar de conversa ou ao mudar modelo, conta ou permissão. `RIZOMA_SEM_PREAQUECER=1` desliga.
- **Autocorreção.** Quando a verificação reprova o turno, o Rizoma devolve o motivo ao agente uma vez, na mesma sessão. Uma nota na conversa avisa. A fila espera, e o gasto da segunda rodada aparece normalmente.
  - No código, o Rizoma passou 8/8 com a autocorreção, contra 3/4 sem ela; só uma execução precisou da segunda rodada.
  - Na resposta longa com verificador, passou 4/4, mas 3 delas precisaram da segunda rodada. O custo mediano subiu de ~US$ 0,05 para ~US$ 0,15.

  `RIZOMA_SEM_AUTOCORRECAO=1` desliga.
- **Continuar no Claude interativo.** Em **Abrir em → Continuar esta conversa no Claude interativo (TUI)**, a mesma sessão abre no Claude Code de terminal, com a conta da conversa.
- **Testes de interface com cliques de verdade** (`egui_kittest`, só nos testes). O app inteiro roda e os botões são achados pelo rótulo de acessibilidade. Os testes cobrem:
  - o commit real num repositório temporário pelo painel;
  - a matriz de uso e o filtro de máquina;
  - a chave de MCP da conversa;
  - a barra lateral.

  Os botões desenhados à mão ganharam rótulo de acessibilidade.
- O comparativo com T3 Code e Claude Code nativo, com mais rodadas, fica em `../Benchmark-Rizoma-v0.0.10.md`.

### v0.0.9 — 18/11/2026

- **Pedir aprovação** usa o canal de permissões do Claude Code e do Codex. **Orientar** envia texto ao turno ativo; o Claude recebe a orientação na próxima oportunidade. Se o provedor não confirmar o recebimento, o texto fica na fila para retomada manual.
- **Usar worktree para esta conversa** cria uma branch a partir do último commit e mantém a conversa, o terminal e o diff na pasta isolada. A pasta e a branch continuam disponíveis após fechar a conversa.
- Turnos com edição são conferidos com o Git quando há um ponto de restauração. Em **Permissões → Configurar verificação**, informe um comando de testes como array JSON, por exemplo ["cargo","test","--locked"]. Ele roda na pasta da conversa antes de a tarefa ser aceita e recebe a resposta pelo stdin, inclusive em consultas sem edição. Falha impede o envio automático da fila.
- Com uma suíte configurada, o pedido informa ao agente que o aplicativo já fará a verificação. As instruções salvas do agente ficam no prefixo do provedor quando suportado. O Git prepara um único índice temporário para produzir o diff e conferir o turno.
- **Uso** mostra passos de ferramenta, falhas, primeira resposta, tempo total e entrada por categoria. A pausa desde o turno anterior fica ao lado da gravação de cache.
- O streaming do app-server do Codex preserva palavras distribuídas em vários fragmentos e separa mensagens distintas.
- A suíte local roda com um comando: cargo test --release --locked. Os cenários reais usam os scripts em tests/benchmark e o relatório comparativo fica em ../Benchmark-Rizoma-v0.0.9.md.

### v0.0.8 — 18/11/2026

- A fila do compositor salva mensagens e anexos na conversa. É possível editar a mensagem em espera. Quando o app reabre, o turno é interrompido ou falha, use **Retomar fila** para autorizar o próximo envio.
- O texto das notas anexadas divide um teto de 7.500 caracteres por envio. A sobra de uma nota curta fica disponível para as longas. Todas as fontes continuam no pedido. Arquivos locais grandes entram por referência sem serem lidos por completo na interface.
- O Uso mostra separadamente o que Claude Code e Codex informam: entrada sem leitura de cache, leitura e gravação de cache, raciocínio, tempo até o primeiro texto e duração do turno. Campo ausente no protocolo fica ausente na tela.
- Os deltas do streaming são gravados em lote, com gravação imediata do ID de sessão e do resultado. Um canal que fecha após o resultado já entregue não cria uma segunda conclusão.
- O diff do turno compara com o ponto salvo imediatamente antes do envio, no índice temporário. A aba **Pasta agora** continua mostrando o diff desde o último commit.
- A compilação de produção usa Thin LTO para reduzir o tamanho do executável.
- O efeito contínuo fica na tela inicial vazia, a 20 quadros por segundo. As transições e o streaming continuam em todas as telas.
- Referências consultadas para esta versão: [fila do compositor](https://github.com/pingdotgg/t3code/blob/0c6d0ee8/docs/user/composer.md#queued-messages) e [contabilidade de uso do Claude](https://github.com/pingdotgg/t3code/blob/0c6d0ee8/apps/server/src/provider/ClaudeTurnTokenUsage.ts). Licença dos trechos derivados em [LICENSE-T3-CODE](LICENSE-T3-CODE).

#### Medição de contexto no Claude Code

Benchmark de 18/11/2026 com Sonnet 5.5, esforço baixo, 12 notas sintéticas e quatro sessões isoladas do mesmo Claude Code. A tarefa extraía 12 números. Os quatro resultados coincidiram com a resposta esperada. Os dois pares foram executados em ordens inversas.

| Caso | Caracteres do pedido | Tokens de entrada | Tokens de saída | Custo equivalente à API | Duração |
| --- | ---: | ---: | ---: | ---: | ---: |
| Formato v0.0.7, A | 19.626 | 41.907 | 25 | US$ 0,0797834 | 2,953 s |
| Formato v0.0.8, A | 9.126 | 38.511 | 25 | US$ 0,0425192 | 3,281 s |
| Formato v0.0.8, B | 9.126 | 38.511 | 25 | US$ 0,0073919 | 2,969 s |
| Formato v0.0.7, B | 19.626 | 41.907 | 25 | US$ 0,0100625 | 3,125 s |

Entrada inclui cache lido e gravado, que têm preços diferentes. A amostra mede a mudança no pedido entregue ao CLI. A comparação completa de desempenho e qualidade entre Rizoma, T3 Code e os CLIs em tarefas de programação continua pendente.

### v0.0.7 — 18/11/2026

Lógica portada do código-fonte do [t3code](https://github.com/pingdotgg/t3code) (MIT), clonado do GitHub em 18/11/2026 (commit `0c6d0ee8`), com funções agênticas.

- **Conta do Claude por thread.** Cada conta é uma pasta de configuração do Claude Code (`CLAUDE_CONFIG_DIR`), como as instâncias de provedor do t3code. A **Padrão** é o `~/.claude`. **+ Adicionar conta** cria a pasta em `claude-contas\<id>` e abre um console com `claude auth login`; **Console (API)** faz o mesmo para uma conta cobrada por uso. A conta fica no seletor de modelo do compositor e no Uso. Trocar a conta de uma thread abre uma sessão nova nessa conta.
- **Sonnet 5.5** (`claude-sonnet-5-5`) no seletor do Claude Code. O CLI 2.1.283 ainda não lista o apelido, mas aceita o id completo; conferido com um turno real (o `modelUsage` voltou com `claude-sonnet-5-5`).
- **Uso ao vivo com troca de modelo.** O Uso abre dentro do Início, como gaveta à direita, e também fica no topo da aba Uso. Ele mostra:
  - a conta;
  - o **modelo desta thread**, que vale a partir da próxima mensagem, na mesma sessão;
  - o esforço;
  - o **contexto da thread**, com a barra de 80% / 90% do t3code;
  - o **uso por modelo** da thread;
  - as **janelas de limite**, com a barra do que resta, a marca de ritmo e o "renova em".

  O uso do Claude vem do próprio CLI, por duas fontes:
  - `claude -p "/usage"` responde sem chamar o modelo (custo zero);
  - o `rate_limit_event` de cada turno.

  O ChatGPT continua lido da conta pelo `codex app-server`.
- **Compositor do t3code:**
  - `@` busca arquivos da pasta (lista do git, até 25 mil) e menciona o caminho;
  - `/` abre os comandos `/modelo`, `/esforco`, `/conta`, `/planejar`, `/criar`, `/conversar`, `/limpar` (sessão nova), `/compactar` (o `/compact` do Claude), `/novo`, `/uso`, `/automacoes`, `/contexto`, `/diff` e `/terminal`;
  - setas, Enter e Tab escolhem; Esc fecha.
- **Fila.** Com o agente trabalhando, Enter põe a mensagem na fila, e ela sai quando o turno termina. **Enviar agora** para o turno e manda a primeira da fila (o `restart` do t3code).
- **Anexo de contexto** dentro do Início, num popover que sobe do clipe, com quatro abas:
  - **Arquivos** da pasta;
  - **Obsidian**;
  - **AI Memory**;
  - **Imagem**: no Codex vai como `--image`; nos outros CLIs, o caminho vai no pedido.

  Vários contextos vão juntos, num envelope `<contexto>` com título e fonte de cada nota.
- **Automações dentro do Início.** Painel flutuante com os bots, as rotinas de cada um (Editar, Pausar/Retomar, Rodar agora, Ligar a outro bot), **+ Nova rotina** e as esteiras. Usa os mesmos pedidos com confirmação da aba Automações.
- **Raciocínio e plano na linha do tempo.**
  - O raciocínio do modelo (Claude `thinking_delta`, Codex `reasoning`) aparece como **Pensando… / Pensou**, recolhido na primeira linha.
  - O plano do agente (`TodoWrite`, `todo_list`) vira um cartão com o progresso.
  - Cada resposta mostra o modelo que respondeu.
  - Uma troca de modelo no meio da thread deixa um divisor.
- **Desfazer este turno.** Antes de um turno que pode editar, numa pasta com git, o Rizoma guarda um ponto de restauração numa ref própria (`refs/rizoma/checkpoints/…`), com um índice temporário, sem tocar no índice nem nos commits da pessoa. **Desfazer este turno** (com confirmação) volta os arquivos e apaga só os arquivos novos do agente; arquivos ignorados pelo `.gitignore` não são tocados. A próxima mensagem avisa o agente.
- **Medidor de contexto** no compositor: um anel com o percentual. Clicar abre o Uso.
- **Animações:**
  - janelas, menus e painéis na curva de gaveta do t3code (`cubic-bezier(0.32, 0.72, 0, 1)`);
  - barra lateral, diff e terminal deslizam;
  - mensagens novas sobem e aparecem;
  - barras e anel de uso preenchem aos poucos.

  Tudo desliga com `RIZOMA_SEM_ANIMACAO=1`.
- **Correções com teste de regressão:**
  - o apelido `fable` repetia o rótulo do modelo extra da conta, e o seletor mostrava "Fable 5.2 · 1M" duas vezes;
  - o cache da conta passou a dizer Fable 5.1, e o apelido herdava a versão errada;
  - uma mensagem na fila de outra thread sairia com o modelo e o acesso da thread aberta.
- **Desenho das janelas** a partir dos mockups do Sett Conteúdo (Uso como gaveta à direita, Automações como painel com tabela e chave Ativa/Pausada, Anexo como balão que sai do clipe), na paleta e nas fontes do app.
- **Não entrou:**
  - aprovação no meio do turno (o t3code usa o `canUseTool` do SDK);
  - "steer" dentro do mesmo turno (exige a entrada stream-json do SDK); aqui "Enviar agora" interrompe e reenvia;
  - títulos gerados por modelo;
  - worktrees;
  - commit/push/PR pelo painel;
  - ditado e navegador embutido.

### v0.0.6 — 18/11/2026

- **Nomes com versão** no seletor: Fable 5.2 (modelo extra da conta do Claude neste computador), Opus 5.5 e Sonnet 5. Sonnet 5.5 não aparece neste Claude Code. O id enviado ao CLI continua o apelido curto (`fable`, `opus`, `sonnet`) quando é isso que o CLI aceita.
- **Esforço** num trilho só, no estilo do Claude, com uma linha sobre o gasto de tokens. Baixo gasta menos.
- **Acesso total**: Claude `bypassPermissions`, Codex `danger-full-access`, Hermes com terminal e execução de código. No OpenCode o acesso total é o mesmo que pode editar (`--auto`); não há flag mais larga.
- **Modo Criar**, ao lado de Conversar e Planejar. Não força só leitura. A instrução pede o menor diff e uma conferência curta. Planejar continua só leitura e ganha se os dois estiverem ligados.
- **Agentes do Rizoma**, criados no Início ou em Automações. Cada um roda por um CLI, com a instrução na frente do pedido. Os bots do OpenBot não foram copiados: continuam no OpenBot e são operados da esteira.
- **Clipe, projeto e pasta** ficam no Início. Dá para escolher nota do Obsidian, do AI Memory ou um arquivo/pasta do computador. Arquivo binário entra só com o caminho.
- **Uso e Automações** abrem uma prévia no Início. A aba inteira continua no botão “Abrir a aba”.
- **Claude Desktop** aparece ao lado do Claude Code, com os percentuais de 5 h e da semana. O arquivo não traz o nome do plano nem o preço, então a tela não mostra “US$ 20”.
- **Rolagem**: clique na faixa da direita, ou o botão do meio, desce sozinho. A roda do mouse para.
- **Mapa de esteiras** em curvas, com menos fitas (até 12 soltas, até 8 com um bot em foco) e sem o contorno que serrilhava a faixa.
- **Não entrou nesta versão**: worktrees, aprovação no meio do turno, anexo de imagem, atalhos `@` e `/`, ditado e navegador embutido. A leitura da interface do OpenBot no X, do T3 Code e do Claude Code não foi feita nesta entrega. O harness continua o dos CLIs já instalados.

### v0.0.5 — 18/11/2026

- **Início:** barra lateral de projetos e threads, conversa com a mensagem em bolha e a resposta em texto corrido, grupo de trabalho recolhível, cartão de arquivos alterados, compositor flutuante com pílulas (destino, modelo e esforço, Conversar/Planejar, permissões), painel de diff, terminal embutido, paleta de comandos (Ctrl+K) e atalhos de teclado.
- **Cinco abas**: Início, Memória, Modelos, Automações e Uso. Cabeçalho novo, com as abas em pílulas.
- **Memória** junta o Acervo do Obsidian e o AI Memory: uma busca procura nos dois e mostra os resultados juntos.
- **Modelos** (antes Grafo) ficou só com ferramentas e modelos. O grafo de notas do Obsidian saiu.
- **Automações**: mapa de esteiras organizado em duas colunas (quem entrega, quem recebe), com seleção de bot e painel para configurar modelo e esforço, começar chat novo, criar rotina e ligar a outro bot.
- **Uso** (antes IAs locais): assinaturas e uso no topo, depois os bots, os runtimes e as ferramentas instaladas. O uso do ChatGPT / Codex passa a vir da conta, na hora, pelo `codex app-server`.

### v0.0.4 — 18/11/2026

- **Esteiras editáveis** na aba Automações: cada rotina tem **Editar** (nome, agenda, ativa e instrução, com prévia do que muda), **Pausar/Retomar**, **Rodar agora** e **Ligar a outro bot**; cada ligação tem **Desligar**. Tudo pede confirmação. O painel **Alterações enviadas** acompanha cada pedido até a resposta.
- **Assinaturas só com contas reais**: entram só as contas com dado neste computador, com **Atualizar agora**. O **Grok** normal entrou (plano SuperGrok Plus do cache da conta e sessões dos últimos 30 dias); o app Grok Bot, sem conta registrada, saiu das assinaturas.

### v0.0.3 — 18/11/2026

- Início virou um harness agêntico: threads por projeto, conversa com Claude Code, Codex, OpenCode, Hermes ou qualquer bot do OpenBot, resposta ao vivo, passos, arquivos alterados e diff.
- Aba Passagens removida; nova aba Automações; Grafo abrindo em Ferramentas e modelos; grafo de notas refeito; Acervo organizado; IAs locais só com IAs de texto; atualização ao vivo.

### v0.0.2 — 17/11/2026

- Animações, Passagens com envio direto, grafo Ferramentas e modelos com logos, **+ Novo projeto**.

### v0.0.1 — 17/11/2026

- Primeira versão, implantada pelo Codex: Início, Acervo, Grafo do Obsidian, AI Memory, Passagens (copiar e abrir) e IAs locais, ponte MCP `rizoma-local`.

## Início

O Início é inspirado no [t3code](https://github.com/pingdotgg/t3code) (MIT), com arquitetura e interface portadas para Rust/egui.

- **Barra lateral** (Ctrl+B esconde): **Buscar** abre a paleta de comandos; **Nova thread** (Ctrl+N); os **projetos** do AI Memory, recolhíveis, com as threads de cada um. Cada thread mostra o título, há quanto tempo foi usada, as linhas `+N −N` do último diff e um ponto de estado (âmbar pulsando: trabalhando; menta: pronta; vermelho: com erro). O `+` no projeto abre uma thread nova nele; botão direito apaga a thread. No rodapé, atalhos para Automações e Uso e o estado ao vivo.
- **Cabeçalho da conversa**: título, projeto e branch do git, e os botões **Diff** (Ctrl+D), **Terminal** (Ctrl+J) e **Abrir em** (terminal do CLI, já com o pedido se houver texto no compositor; Explorador de arquivos; copiar o caminho).
- **Linha do tempo**: a mensagem de quem pede fica numa bolha à direita; a resposta do agente vem em texto corrido, com Markdown completo (títulos, listas aninhadas e de tarefas, tabelas, citações, blocos de código com **Copiar**). O grupo **Trabalhou por 42s · 6 passos** abre os passos, cada um com o ícone e o título curto do que foi feito (“Leu README.md”, “Rodou cargo”, “Editou main.rs”); enquanto o agente trabalha, o grupo fica aberto e mostra **Trabalhando há…**. O cartão **arquivos alterados** lista cada arquivo com `+N −N` e abre o diff. Cada resposta tem **Copiar** e **Guardar na memória**.
- **Compositor** flutuante: Enter envia, Shift+Enter quebra a linha. As pílulas escolhem o **destino** (Claude Code, Codex CLI, OpenCode CLI, Hermes Agent, Grok CLI ou um agente do Rizoma), o **modelo e o esforço** (lidos das fontes de cada CLI), o modo **Conversar** ou **Planejar** e as permissões **Só leitura** ou **Pode editar**. O clipe leva uma nota da Memória como contexto. O botão redondo envia; enquanto o agente trabalha, ele vira **Parar**.
- **Thread nova**: a chamada “O que vamos construir hoje?”, o compositor no centro, o projeto e a pasta da thread, e as assinaturas e as próximas rotinas.
- **Painel de diff**: **Última resposta** (o diff guardado na thread) ou **Pasta agora** (o que mudou em relação ao último commit), com a árvore de arquivos e o diff empilhado, em verde e vermelho.
- **Terminal**: gaveta redimensionável que roda comandos do PowerShell na pasta da thread, com histórico (setas) e **Parar**. Não é um terminal interativo: cada comando roda até terminar.
- **Paleta de comandos** (Ctrl+K): ações, thread nova com qualquer CLI ou agente, threads recentes e projetos, com busca inteligente (palavras, trechos, sem acento, um erro de digitação).
- **Atalhos**: Ctrl+K paleta, Ctrl+N thread nova, Ctrl+D diff, Ctrl+J terminal, Ctrl+B barra lateral, Ctrl+Shift+[ e Ctrl+Shift+] thread anterior e próxima.

Como cada destino roda: os CLIs rodam sem console, com o pedido por stdin, pelo motor de `src/sessions.rs`. **Só leitura** e **Pode editar** viram a permissão de cada CLI (Claude Code: `dontAsk` com só `Read`, `Glob` e `Grep` / `acceptEdits`; Codex: sandbox `read-only` / `workspace-write`; OpenCode: agente `plan` / agente padrão; Hermes: sem ou com ferramentas de arquivo). **Planejar** usa o modo de plano do CLI quando existe (Claude Code, OpenCode) e, nos outros, uma instrução antes do pedido, em só leitura.

Desde a v0.0.7: conta do Claude por thread, menções `@` e comandos `/`, fila de mensagens, anexo de contexto e de imagem, raciocínio, plano do agente, medidor de contexto, desfazer turno e as janelas de Uso, Automação e Anexo dentro do Início (ver o histórico acima). Aprovação no meio do turno, orientação no mesmo turno e worktree por thread entraram na v0.0.9; commit, push e PR pelo painel, títulos por IA e o histórico de uso em matriz, na v0.0.10. Na v0.0.12 entraram a troca de provedor com histórico, os turnos com o app fechado, a configuração por projeto, a prévia do site, o acompanhamento da CI, as issues e o guia de revisão. Recursos fora do escopo atual: bifurcar conversa, acesso remoto e celular, ditado, um navegador embutido de verdade (a prévia é por capturas) e o painel de PRs vinculados com comentários de revisão.

As threads ficam em `harness-threads.json`, na pasta local do Rizoma. Com `RIZOMA_SESSOES_ISOLADAS=1`, as sessões dos CLIs não carregam hooks, MCP nem instruções globais; sem isso, os hooks do vault registram as sessões como em qualquer uso dos CLIs.

## Memória

O vault do Obsidian e o AI Memory numa tela só.

- **Uma busca**: procura no texto das notas do vault e nas memórias do projeto escolhido, e mostra os resultados juntos, cada um com a etiqueta da origem (Obsidian ou AI Memory). Os botões **Tudo**, **Obsidian** e **AI Memory** restringem. Enquanto você digita, a lista de notas abaixo já filtra por título e caminho.
- **Projetos do AI Memory**: escolher o projeto, abrir a ficha (duplo clique), **+ Memória**, **+ Projeto** e **+ Nota no Obsidian**.
- **Notas do Obsidian** organizadas por pasta, classe, tipo, tag ou mês, com os filtros **Só notas autorais**, áreas, classes e tags, todos com contagem. A fonte é o índice local do plugin (`%LOCALAPPDATA%\Rizoma\knowledge\index.sqlite`), só para leitura. Nada no vault é movido.
- A **prévia** de qualquer resultado tem **Levar para o Início** (vira contexto do próximo pedido) e **Abrir no Obsidian** ou **Criar rascunho no vault**.

## Modelos

Liga cada ferramenta deste computador aos modelos que ela usa, com o logo de cada um. Clique numa ferramenta para ver conta e assinatura, uso e modelos; clique num modelo para ver quem o usa. O modelo dos CLIs vem do arquivo de configuração de cada um.

O grafo de notas do Obsidian saiu na v0.0.5, a pedido. O grafo nativo continua no próprio Obsidian.

## Automações

Rotinas do Rizoma: um agente (Claude Code, Codex ou Grok) trabalhando sozinho num projeto, em hora marcada ou por gatilho. O motor é próprio (`src/rotinas/`) e guarda tudo em `rotinas.json`, na pasta local; a `agenda.json` das versões anteriores é lida uma vez e fica como está.

- **Gatilhos**: manual, a cada intervalo, em dias da semana num horário, data única, cron e ao abrir o Rizoma.
- **Destino**: thread nova, uma thread existente ou a memória do projeto.
- **Com o app fechado**: um horário perdido fica registrado uma vez como perdido (ou roda uma vez, se a rotina pedir para recuperar); nada dispara em rajada. Opcionalmente, o Agendador do Windows abre o app no horário.
- Cada execução tem prazo, pode ser cancelada e fica no histórico. O turno roda no executor do app, sem janela de console.

## Uso

- **Assinaturas e uso**, só com contas que têm dado real, com **Atualizar agora**:
  - **ChatGPT / Codex**: plano e janelas de 5 h e da semana lidos **da conta, na hora**, pelo `codex app-server` (método `account/rateLimits/read`), sem abrir conversa nem gastar cota. Relido a cada dois minutos enquanto a tela está aberta. Se a leitura falhar, vale o último turno gravado em `~/.codex/sessions`, com aviso.
  - **Claude**: plano, conta mascarada e uso da semana, do cache que o Claude Code grava em `~/.claude.json`. Desde a v0.0.7, o painel **Conta, modelo e limites ao vivo** (no topo desta aba e no Uso do Início) lê cada conta com `claude auth status --json` e `claude -p "/usage"`, que o CLI responde sem chamar o modelo, e atualiza as janelas a cada turno pelo `rate_limit_event`.
  - **Grok**: plano do cache da conta em `~/.grok` e sessões dos últimos 30 dias. O limite do plano não sai pelo CLI nesta versão do Grok.
  - **Hermes** e **OpenCode**: tokens e custo registrados localmente.
- **Ferramentas instaladas**, com Abrir, Conversar e Detalhes.

O Rizoma não lê arquivos de credencial (`.credentials.json`, `auth.json`, `.env`).

## Ao vivo

Uma thread confere a cada 1,5 s os arquivos de configuração dos harnesses, os bancos do OpenCode e do Hermes, as pastas de instalação e o índice do vault. Quando algo muda, o Rizoma relê as fontes em até 2 s e atualiza as telas, mesmo com a janela em segundo plano. Sem mudança, há uma releitura por minuto.

## Projetos

**+ Projeto**, na Memória, cria um projeto: nome, identificador, onde o trabalho acontece e descrição. O Rizoma grava a ficha `notes/projeto.md` em `local/<identificador>` no AI Memory e acrescenta o projeto a `projects.json`, sem sobrescrever nada.

## Testes

`cargo test --release --locked` roda a suíte inteira (239 testes na v0.0.7; os de regressão ficam junto do módulo, com o comentário "Regressão vX.Y.Z" e o defeito original): leitores das fontes contra bancos falsos, índice do vault falso, motor de rotinas (`src/rotinas/testes.rs`), uso do Codex pela conta (`uso_do_codex_vem_da_conta_e_nao_do_ultimo_turno`), motor de sessões, diff, linha do tempo, Markdown, modelos, atalhos e busca da paleta (com os casos de teste portados para Rust), terminal, ícones, fontes e componentes da interface.

Testes manuais (`--ignored`), porque usam serviços reais: `cria_projeto_real` (AI Memory isolado) e `sessao_real` (uma sessão curta de cada CLI, em modo isolado e só leitura).

Os testes do grafo de notas saíram junto com o grafo, removido de propósito na v0.0.5.

## Ponte MCP

A ponte oferece busca, leitura e captura no Obsidian e busca, leitura e escrita por projeto no AI Memory. Nos clientes deste computador, `rizoma-local` foi registrado no Claude Code, Codex, OpenCode e Hermes.

## Código e dados

- `src/desktop.rs`: janela, navegação, dados vivos e componentes. Em `src/desktop/`: `t3.rs` (núcleo da tela Início), `agentico.rs` (janelas dentro do Início, contas, uso ao vivo, menus `@` e `/`, fila, raciocínio, plano, contexto e desfazer), `inicio.rs` (envio, acompanhamento e Markdown), `icones.rs` (ícones de traço), `memoria.rs`, `agenda_view.rs` (rotinas na janela), `paineis.rs` (Automações, Uso e o painel de Modelos).
- `src/t3/`: lógica portada do t3code para Rust, sem interface: `diff.rs`, `timeline.rs`, `markdown.rs`, `models.rs`, `keys.rs`, `composer.rs` (gatilhos, busca de arquivos, comandos), `limits.rs` (janelas, ritmo, contexto) e `checkpoint.rs` (pontos de restauração no git). `src/contas.rs`: contas do Claude, estado e `/usage`. `src/sessions.rs` é o motor de sessões dos CLIs. Escritos pelo Sett Claude.
- v0.0.10: `src/textgen.rs` (títulos, commit e PR pelo Haiku), `src/gitops.rs` (status, commit, push, ramo e PR), `src/ledger.rs` (histórico incremental, preços e matriz), `src/desktop/extras.rs` (as telas disso e o pré-aquecimento) e `src/desktop/ui_tests.rs` (testes de clique).
- `src/desktop/entrada/` (v0.1.5): a abertura animada, do app abrindo até o Início, no ritmo de `referencia/video-entrada.mp4` esticado a 10,5 s. Ao fim abre o Início sozinha. Um clique ou tecla pula; não roda com `RIZOMA_SEM_ANIMACAO=1`, com "Efeitos de animação" desligado no Windows ou com a chave em Configurações › Aparência desligada. Não há "Entrar" nem "Não mostrar de novo". As imagens são encaixes em `assets/entrada/` (tabela em `entrada/imagens.rs`), embutidas pelo `build.rs` quando existem e trocadas por um substituto neutro quando faltam; título, logo, cursores e gravuras saem em cinza (R=G=B), sem duotone. O título usa a Rizoma Serifa (Linux Libertine G recortada e renomeada, OFL: `assets/Rizoma-Serifa-OFL.txt`). Na prévia, `RIZOMA_PREVIEW_ENTRADA=<segundos>` congela a abertura nesse instante (`RIZOMA_PREVIEW_ENTRADA_SEM_IMAGENS=1` mostra só os substitutos).
- `src/marca.rs` (v0.1.6): o único ponto de carga da logo do Rizoma (R branco no quadrado preto). `assets/logos/rizoma.ico` (16 a 256 px) e `assets/logos/rizoma.png` (o maior quadro, 256×256) dão o ícone da janela e da barra de tarefas (`ViewportBuilder::with_icon`) e a logo da abertura; `assets/entrada/logo.png` é uma cópia byte a byte para quem gera as imagens da abertura. O ícone do executável ainda não é embutido (falta um compilador de recursos no `Cargo.lock`).
- `src/term.rs` (terminal), `src/uso.rs` (uso do Codex pela conta), `src/threads.rs`, `src/fontes.rs`, `src/rotinas/`, `src/acervo.rs`, `src/ecosystem.rs`, `src/harness.rs`, `src/local.rs`, `src/mcp.rs`, `src/motion.rs`.
- **Origem e licenças.** O Início, `src/t3/` e partes de `src/sessions.rs` são adaptados do [t3code](https://github.com/pingdotgg/t3code), MIT, Copyright (c) 2026 T3 Tools Inc.; o aviso está no topo de cada arquivo. O motor de rotinas foi escrito do zero. Do [OpenBot](https://github.com/nightly-labs/openbot), cuja licença é PolyForm Noncommercial 1.0.0 (não permite uso comercial), só o desenho das rotinas foi estudado; nenhuma linha de código foi copiada.
- **Referência do T3 Code para a paridade.** A última comparação foi com o commit [`dcc96ebd`](https://github.com/pingdotgg/t3code/commit/dcc96ebd84ce57b687e51e128dfbe87366458098) do t3code (02/12/2026), contra o `0c6d0ee8` da portagem original. Daí vieram: links do terminal sem os `**` do realce e com a linha de `File "x.py", line 12` e `run.sh: line 3` ([#47221](https://github.com/pingdotgg/t3code/pull/47221), [#46922](https://github.com/pingdotgg/t3code/pull/46922), [#47119](https://github.com/pingdotgg/t3code/pull/47119)); prévia de CSV com `;` ([#47342](https://github.com/pingdotgg/t3code/pull/47342)); notas de rodapé fora de código recuado ([#46987](https://github.com/pingdotgg/t3code/pull/46987)); trecho da busca sem cortar emoji ([#47027](https://github.com/pingdotgg/t3code/pull/47027)). Licença dos trechos derivados em [LICENSE-T3-CODE](LICENSE-T3-CODE).
- Os mockups de interface da v0.0.5 foram gerados pelo Sett Conteúdo com a geração de imagens do Codex.
- Configuração, threads e wiki do AI Memory ficam em `%LOCALAPPDATA%\Rizoma\desktop`.
- Para recompilar em Windows x64 GNU: `cargo build --release --locked`, com Rust e `dlltool.exe` do MinGW no PATH (o toolchain usado está em `..\toolchain`). As capturas da documentação usam `--features preview` e as variáveis `RIZOMA_PREVIEW*`. Animações: `RIZOMA_SEM_ANIMACAO=1` desliga tudo.
