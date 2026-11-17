# Rizoma Desktop

Interface nativa em Rust para o vault Rizoma no Obsidian. O AI Memory de Fábio Akita roda localmente em `127.0.0.1:49376`. Esta instalação usa a versão **3.4.7**, consultada no GitHub em 17/11/2026. O pacote Windows foi verificado pelo SHA-256 publicado. [Release oficial](https://github.com/akitaonrails/ai-memory/releases/tag/v3.4.7)

## Passagens

O projeto inicial é **Rizoma** e o destino padrão é **OpenBot / Sett**, quando o bot aparece no inventário. Escolha o projeto na passagem e o identificador segue no contexto copiado. Na aba **AI Memory**, o seletor mostra a origem dos projetos e **Abrir ficha do projeto** recupera a ficha do escopo selecionado.

1. No app, abra **Acervo** ou **AI Memory**, faça uma busca, escolha o resultado e clique em **Levar nota**.
2. No Obsidian, você também pode abrir uma nota, abrir a paleta de comandos e executar **Levar nota atual para um agente**. Voltando a abrir o Obsidian, os comandos novos são carregados.
3. Em **Passagens**, escolha Claude Code, Grok Bot ou OpenBot. No OpenBot, a lista mostra os bots do inventário. Escreva a tarefa e confira o trecho e a origem no painel de prévia.
4. **Copiar contexto** copia a passagem. **Abrir** também abre o aplicativo de destino. Cole no chat ou no bot escolhido. O envio é feito na conversa.
5. **Guardar no AI Memory** abre o formulário para salvar a passagem com sua origem e o projeto. Na tela **AI Memory**, pesquise por assunto, título ou por “Passagem” para recuperar o contexto.

O **Acervo** consulta o índice de notas do plugin do Obsidian. **Nova nota** e **Criar rascunho no vault** criam Markdown novo no inbox com origem. O **AI Memory** tem uma wiki local por projeto. A passagem de conteúdo entre as duas memórias é explícita, com prévia. A captura nesta versão é sob demanda.

## Grafo

A aba **Grafo** recebe os links Markdown resolvidos pelo Obsidian do vault aberto. É possível buscar uma nota, explorar suas conexões e abrir a fonte. **Abrir grafo nativo no Obsidian** abre a vista global. Enquanto o Obsidian está aberto, a ponte atualiza o grafo quando o vault muda. Quando fechado, a última leitura permanece disponível.

## Ponte MCP

A ponte oferece busca, leitura e captura no Obsidian e busca, leitura e escrita por projeto no AI Memory. O processo inicia a memória local quando necessário. A VPS está fora da operação deste projeto.

Nos clientes diretos deste computador, `rizoma-local` foi registrado no Claude Code, Codex, OpenCode e Hermes. Claude Code, OpenCode e Hermes confirmaram a conexão. Abra uma sessão nova para carregar as ferramentas.

No OpenBot 0.72.0, o cadastro customizado fica em **Marketplace → Apps → Add custom**. Use nome `rizoma-local`, transporte **stdio**, o executável instalado como comando e `--mcp` como argumento. Use **Test connection** antes de disponibilizar para um bot. [Notas oficiais do OpenBot](https://openbot.run/changelog)

```text
Comando: C:\Users\berrr\AppData\Local\Rizoma\desktop\Rizoma.exe
Argumento: --mcp
```

## Código e dados

- `src/desktop.rs` contém as telas. `src/local.rs` conecta ao plugin do vault e ao executável oficial. `src/mcp.rs` expõe as ferramentas aos clientes.
- As fontes e a arte do app estão em `assets/`. O conceito visual e a tela de Passagens foram gerados com o ImageGen a partir do conceito visual da Sett Company. Os prompts usados estão em `design-prompts.md`.
- O catálogo é regenerado com `python inventory_windows.py --report inventario.md`. Ele consulta metadados, sem importar conversas ou conteúdo de credenciais.
- `seed_projects.py` registra as fichas identificadas na instalação original. `install_graph.py` acrescenta a exportação de links ao plugin existente e guarda uma cópia anterior fora do vault.
- Configuração e wiki do AI Memory ficam em `%LOCALAPPDATA%\Rizoma\desktop`. O pacote de código inclui `prepare_windows.py` para preparar a pasta com o binário oficial, seu arquivo LICENSE e o caminho do vault.
- Para recompilar em Windows x64 GNU, use `cargo build --release --locked` com Rust e `dlltool.exe` do MinGW no PATH. A configuração do projeto usa o linker LLD do Rust. O executável pode ser usado pela interface ou com `--mcp` via stdio.
