---
type: Specification
title: Fields, Árvore e Tabela
description: Campos ocultos no Diagrama e as Visões em Árvore e em Tabela, com uma Seleção compartilhada.
tags: [especificacao, marco-2, visoes]
---

# Fields, Árvore e Tabela

## Fields

- Ocultar vale pelo nome da chave, em todo o **Documento**. Um **Campo oculto** com objeto ou array leva junto a linha e os **Nós** abaixo dela. Vale só para o **Diagrama**.
- **Painel não modal** ao lado do Diagrama, que fica mais estreito enquanto ele está aberto. Tem busca, marcar e desmarcar tudo e contagem por chave. Traz todos os nomes de chave do Documento, em ordem alfabética, sem diferenciar maiúsculas nem acentos. Cada marcação vale na hora: a chave marcada aparece, e a desmarcada fica oculta.
- Com uma busca, marcar e desmarcar tudo vale só para as chaves achadas. Na caixa da busca, `↑` e `↓` escolhem uma chave, `Enter` a marca ou desmarca, e `Esc` fecha o painel.
- Uma chave oculta que o Documento já não tem continua na lista, com contagem zero, para poder ser marcada.
- **Sinalização:** o botão Fields ("Campos", em português), no canto do Diagrama, mostra a contagem de chaves ocultas, e cada Nó afetado ganha no fim a linha "N Campos ocultos", que abre o painel com um clique, `Espaço` ou `Enter`. O painel também abre pelo menu do Diagrama.
- Ao ocultar ou mostrar chaves, o Nó que estava à vista fica no mesmo lugar da tela. Se ele sumiu, vale o que o contém.
- A **Seleção** que ficou oculta passa à linha "N Campos ocultos", em que nenhuma ação edita o Documento. O **Lote** conta só os Campos que aparecem.
- A lista fica guardada por arquivo no perfil e volta ao reabrir. São lembrados os 200 arquivos em que ela mudou por último. "Salvar como" leva a lista para o novo arquivo. Documento sem arquivo a guarda com a aba restaurada.
- Com **Erro**, continua funcionando, com as chaves da última versão válida.
- Na [exportação](./exportacao.md), os Campos ocultos ficam fora da imagem, e a linha "N Campos ocultos" aparece.

## Visões

- Combináveis: Diagrama e **Árvore** lado a lado em cima, **Tabela** embaixo, com divisórias redimensionáveis e pelo menos uma **Visão** ligada. O padrão é só o Diagrama.
- O arranjo (Visões ligadas e divisórias) é guardado como o Fields.
- **Uma Seleção por Documento:** selecionar em uma Visão seleciona o mesmo item nas outras, rola até ele e destaca o trecho no **Texto**. O Diagrama abre o **Lote** que contém o item.
- **Violações** também aparecem na Árvore e nas células da Tabela.
- Com Erro, Árvore e Tabela congelam como o Diagrama: esmaecidas, com navegação e cópia livres e edição bloqueada.
- A [busca de Campos](./busca.md#marco-2) vale para as três.

## Árvore

- As mesmas [ações de edição do Diagrama](./edicao-no-diagrama.md), com as mesmas regras e atalhos. `←` e `→` recolhem e expandem.
- Mostra todos os Campos, inclusive os ocultos no Diagrama. Selecionar um deles, na Árvore ou no Texto, leva o Diagrama ao Nó pai e marca a linha "N Campos ocultos".
- **Recolher** é independente em cada Visão. Selecionar um item recolhido em outra Visão expande, nela, só o caminho até ele.
- Rolagem contínua e virtualizada, sem Lotes.
- Abre com o primeiro nível expandido. Linha recolhida mostra o resumo (`{3 chaves}`). Valor longo é cortado com reticências.

## Tabela

- **Segue a Seleção:** mostra o array de objetos que a contém. Seleção fora de qualquer array mantém o último mostrado; sem nenhum, vale o primeiro array de objetos a partir da raiz.
- Aceita só arrays em que todos os itens são objetos. Nos demais, mostra "Selecione um array de objetos".
- Linhas virtualizadas, sem limite. Colunas na ordem da primeira aparição, com rolagem horizontal. As linhas seguem a ordem do Documento, sem ordenação por coluna.
- **Células:** valor simples é editado com as regras de tipo do Diagrama. Célula com objeto ou array mostra o resumo e não edita.
- **Linhas:** inserir, apagar e mover. Renomear coluna e trocar tipo ficam no Diagrama e na Árvore.
- Clicar na linha seleciona o objeto; na célula, o **Campo**.
- **Chave ausente é diferente de `null`:** ausente aparece vazia e esmaecida. Digitar nela cria a chave no fim do objeto, com o tipo mais comum da coluna (texto, se empatar), em um passo do desfazer.

## Histórico

Tickets: [Fields, árvore e tabela](https://github.com/edalcin/openJSONeditor/issues/21), [busca](https://github.com/edalcin/openJSONeditor/issues/22).
