# A ideia de design do Rizoma 0.1.6: uma história dentro do app

Ordem do Bernardo (21/11/2026): a ideia de design é criar uma história dentro do app. Vale para todo worker (cor, telas, direção, animação, logo).

## O ponto de partida
A abertura já conta uma história sem palavras: uma página torta, com cara de "IA", é medida por cinco cursores (claude, codex, grok, opencode, hermes) e vai sendo assentada até virar uma entrada editorial limpa. O rizoma é a raiz que cresce sem centro. O app inteiro continua essa história, em vez de ser um conjunto de telas soltas.

## A narrativa (use como espinha, aprofunde com criatividade, sem inventar fato, preço, endereço ou texto de cliente)
O usuário é quem cultiva o rizoma. Cada uso faz a raiz crescer; cada tela é um capítulo da mesma obra, impressa como gravura numa página de livro. A página é sempre a mesma folha (papel, serifa, gravura na cor do tema); o que muda é o capítulo.

| Tela | Capítulo | Gravura | Movimento-chave |
|---|---|---|---|
| Início / nova conversa | I. A semente | busto/mão da abertura | a página assenta, a pílula respira |
| Chat | II. A conversa | olhos (olhar que acompanha) | texto entra como tinta que seca |
| Busca | III. O olhar | olhos | lupa que foca |
| Bots / grafo | IV. A rede | rede | nós ligando, a raiz se ramifica |
| Automações / esteiras | V. As mãos | maos | fios que se multiplicam |
| Contas / uso | VI. O portal | portal | esfera que acende |
| Memória | VII. O arquivo | moldura | folheio de página |
| Oficina / projetos | VIII. A oficina | oficina-gravura | peças se juntam na mesa |
| Fechamento de jornada (fim de tarefa, resumo do dia) | IX. A escada | escada | sobe até o sol |
| Estados vazios e ociosidade | Nuvens | nuvens-gravura | passa devagar |

## Regras da história
- Uma só voz: calma, editorial, pt-BR, frases curtas (ex.: legenda de gravura, número de capítulo em algarismo romano, epígrafe de uma linha). Texto de interface existente não perde clareza: a história enfeita e orienta, nunca esconde função nem renomeia botão que o usuário precisa achar.
- Continuidade: a transição entre telas vira virar de página (a mesma folha, outro capítulo), nunca outra tela diferente. A raiz da abertura reaparece pequena, discreta, crescendo com o uso (por exemplo no cabeçalho ou na base) sem competir com o conteúdo.
- Os cursores da abertura (claude, codex, grok, opencode, hermes) só aparecem onde o app já mostra esses agentes; não viram decoração fixa.
- A logo é a nova (`referencias/logo-r-icone.ico`), parada, não é redesenhada.
- Cada worker toma só o que é seu (cor, encaixes de gravura, casco/legendas, movimento, logo) e usa esta tabela para ficar coerente com os outros; os textos de capítulo ficam no worker de direção (`src/desktop/atelier.rs`).
