---
type: Specification
title: Exportação de imagem
description: Exportação do Diagrama em PNG e SVG, com limites, fundo, escala e fluxo do diálogo.
tags: [especificacao, marco-1, exportacao]
---

# Exportação de imagem

## Conteúdo da imagem

- O **Diagrama** inteiro como está, não só a parte visível. Ramos recolhidos continuam recolhidos, e entram só os **Lotes** já abertos, com a linha ou o **Nó** de "próximo Lote". Não há exportação de um ramo só: **Recolher** cumpre esse papel.
- Sem **Seleção**, esmaecimento, destaque da busca, barra flutuante, **Campo** provisório nem marcas de **Violação**.
- Com **Erro**, usa o Diagrama congelado, sem a marca de congelado, depois de um **Aviso** de que a imagem não corresponde ao **Texto** atual.
- No tema atual, com o fundo sólido do tema e 30 px em volta. A opção "fundo transparente" vem desmarcada.

## Formatos

- **SVG:** escrito por código próprio a partir do layout, sem limite de tamanho. Os textos são elementos `<text>` com `font-family` `Consolas, monospace` e `textLength` com a largura medida, para que uma fonte substituta não passe da borda do Nó. O que a Consolas não tem, como ideogramas, vai em um `<tspan>` próprio, e só ele troca de fonte.
- **PNG:** gerado desse SVG pelo `resvg`, em 1x, 2x (padrão) ou 3x. Limite de 32 767 px por lado e de 100 megapixels no total. Acima disso, a escala baixa sozinha, com Aviso da escala usada no diálogo e no fim. Se nem em 1x couber, a exportação é recusada e sugere SVG ou recolher ramos.

## Fluxo

- Comando "Exportar imagem…", no menu e por `Ctrl+Shift+E`.
- O diálogo traz formato, escala (só PNG), fundo transparente e os botões "Salvar…" e "Copiar" (PNG na área de transferência, só com esse formato escolhido). "Salvar…" sugere o nome do **Documento** e a última pasta de exportação. As escolhas ficam lembradas quando a exportação começa.
- A exportação usa uma cópia do Diagrama no momento do pedido, em segundo plano, e a edição continua. Depois de 0,5 s, a barra de estado mostra o progresso com "Cancelar". Só há uma exportação por vez.
- Ao salvar, termina com um aviso que oferece "Abrir pasta". Ao copiar, só confirma.

## Histórico

Ticket: [exportação](https://github.com/edalcin/openJSONeditor/issues/18).
