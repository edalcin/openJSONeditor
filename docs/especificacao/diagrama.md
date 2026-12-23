---
type: Specification
title: Diagrama
description: Regras de projeção do JSON em Nós e Campos, layout, Conexões, Lotes, zoom e estabilidade da vista.
tags: [especificacao, marco-1, diagrama]
---

# Diagrama

Cores em [Temas](./configuracoes.md#temas).

## Projeção

| Caso | Resultado |
|---|---|
| Objeto em **Campo** | Um **Nó** com uma linha por Campo, na ordem do **Texto**, chaves duplicadas incluídas. A linha do Campo pai mostra o resumo e liga ao Nó. |
| Array só de objetos | Sem Nó próprio. A linha do Campo mostra o resumo e liga a um Nó por objeto. |
| Qualquer outro array (valores simples, misto ou de arrays) | Um **Nó de lista**, com uma linha por item, numerada pelo índice (`0: a`). Item objeto ou array mostra o resumo e liga ao que contém. `[[1,2],[3,4]]` é uma lista com duas linhas, cada uma ligada à sua lista. |
| Objeto ou array vazio em Campo | `{0 keys}` ou `[0 items]` na linha, sem botão de **Recolher** nem **Conexão**. |

Inserir um valor simples em um array só de objetos faz surgir um Nó de lista entre o Campo e os objetos.

### Nó raiz

Existe sempre, com o nome do arquivo no cabeçalho (`Sem título 1` em Documento novo):

- objeto: seus Campos; `{}` mostra `{0 keys}` e onde inserir;
- array só de objetos: uma linha com o resumo, ligada aos objetos;
- outro array: o próprio Nó raiz é o Nó de lista; `[]` mostra `[0 items]`;
- valor simples: uma linha sem chave.

### Textos

- **Nome do Nó:** objeto em Campo leva a chave (`det`); item leva chave e índice (`orders[0]`); em array aninhado, só o índice do pai imediato (`2[0]`).
- **Resumo:** com singular, no idioma da interface: `{1 key}`, `{2 keys}`, `[1 item]`, `[3 items]`; em português, `{3 chaves}`.
- **Valores:** sem aspas, com escapes decodificados e a cor do tipo. Texto vazio aparece como `""` esmaecido.
- **Chave longa:** uma linha só, cortada com reticências em 40% da largura máxima do Nó. No nome de um Nó, o índice nunca é cortado.
- **Texto longo:** quebra entre palavras e em `\n`, até 3 linhas por Campo; depois, reticências. O valor inteiro aparece ao editar e, ao selecionar, em um painel na borda do canvas mais distante do Campo.
- **Amostra de cor:** só quando o valor inteiro é `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, `rgb()`, `rgba()`, `hsl()` ou `hsla()`. Nomes como `red` não contam.

## Layout

| Assunto | Regra |
|---|---|
| Posição | Colunas por profundidade, cada uma com a largura do seu Nó mais largo. Pai alinhado ao topo dos filhos. |
| Espaçamento | 72 px entre colunas e 18 px entre subárvores. Linha do Campo com 22 px e cabeçalho com 26 px. |
| Largura do Nó | Ajustada ao conteúdo e ao nome do cabeçalho, até 320 px. |
| Fonte | Consolas 13 px, com o nome do cabeçalho em negrito. |
| Conexões | Ortogonais, a partir da linha do Campo: um segmento até o tronco, um tronco vertical por Campo e um ramal por filho. Cantos com raio de 8 px. Troncos de Campos do mesmo Nó ficam a 7 px um do outro, com o Campo de cima mais à direita. |
| Cor do cabeçalho | Vem do nome da chave de origem, por ordem de aparição, em uma paleta de 8 cores que se repete depois da 8ª. Um Nó que vem de um item de lista usa a chave mais próxima acima dele. Mantém-se enquanto a aba está aberta. Nó raiz sem cor da paleta. |

Só o que está na área visível é desenhado.

## Lotes

- Nó com muitas linhas: 100 Campos por **Lote**. A linha "mais N campos ▸" acrescenta o próximo.
- Array de objetos: 100 Nós por Lote. Um Nó tracejado "mais N itens ▸" acrescenta os próximos.
- Busca e seleção pelo Texto abrem o Lote necessário. Para o cursor do Texto, só se faltarem até 50 Lotes.

## Recolher

Botão −/+ na ponta direita da linha do Campo, junto da saída da Conexão. Não altera o Documento. Se a **Seleção** ficar escondida, passa ao Campo recolhido.

## Vista e zoom

- **Mover:** arrastar com o botão esquerdo ou do meio, a roda do mouse (com `Shift`, na horizontal) ou as setas. `Ctrl` com a roda muda o zoom em torno do ponteiro.
- Zoom de 2% a 400%. Abaixo de 35%, só as caixas, sem texto. Abaixo de 20%, também sem Conexões.
- Ao abrir, enquadra o Diagrama com zoom entre 75% e 100%, a partir do Nó raiz. Abas restauradas voltam com a vista que tinham.
- **Estabilidade:** o Nó da ação fica parado na tela depois do novo layout. É o Nó clicado ao Recolher, o Nó editado no Diagrama ou o Nó com o cursor ao editar no Texto. Se ele sumir, vale o pai. Se o pai também sumir, a vista mantém as coordenadas.

## Histórico

Tickets: [projeção](https://github.com/edalcin/openJSONeditor/issues/13), [layout e visual](https://github.com/edalcin/openJSONeditor/issues/14). O protótipo está no branch descartável [`prototype/layout-diagrama`](https://github.com/edalcin/openJSONeditor/tree/prototype/layout-diagrama/prototipos/layout-diagrama).
