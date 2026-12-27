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
- Os botões "Diagrama", "Árvore" e "Tabela", à direita do menu principal, ligam e desligam cada Visão. O da única ligada fica desabilitado. Acima dos [limites de tamanho](./documento.md#limites-de-tamanho), as Visões ficam desligadas juntas.
- O arranjo (Visões ligadas e divisórias entre elas) é guardado como o Fields. A divisória com o **Texto** não é guardada.
- As ações, a edição no lugar e a barra junto à Seleção valem na última Visão com foco. As dicas do Diagrama somem quando ele está estreito demais para elas.
- **Uma Seleção por Documento:** selecionar em uma Visão seleciona o mesmo item nas outras, rola até ele e destaca o trecho no **Texto**. O Diagrama abre o **Lote** que contém o item.
- **Violações** também aparecem na Árvore e nas células da Tabela.
- Com Erro, Árvore e Tabela congelam como o Diagrama: esmaecidas, com navegação e cópia livres e edição bloqueada. A faixa "Desatualizado" aparece uma vez, na primeira Visão ligada, na ordem Diagrama, Árvore e Tabela.
- A [busca de Campos](./busca.md#nas-visões) vale para as três.

## Árvore

- As mesmas [ações de edição do Diagrama](./edicao-no-diagrama.md), com as mesmas regras e atalhos. Inserir e mover contam todos os itens, também os ocultos no Diagrama. Dos objetos de um array, que no Diagrama são Nós, dá para inserir ao lado e trocar a ordem.
- `↑` e `↓` passam às linhas vizinhas. `→` expande ou, se já está expandido, entra no primeiro item. `←` recolhe ou, se não há o que recolher, vai ao que contém o item. `Espaço` também recolhe e expande, e `Esc` limpa a Seleção.
- Cada linha mostra a chave ou, em um array, a posição do item. A do topo é `$`. O recuo para de crescer na metade da largura.
- A barra com as ações fica ao lado da linha selecionada ou, se não cabe, no rodapé, para não cobrir outra linha.
- O cursor do Texto marca a linha do item em que está ou, se ela não aparece, a do ramo recolhido que o contém. Se a preferência "As Visões seguem o cursor do Texto" está ligada, a Árvore rola até ela, sem expandir nada.
- Mostra todos os Campos, inclusive os ocultos no Diagrama. Selecionar um deles, na Árvore ou no Texto, leva o Diagrama ao Nó pai e marca a linha "N Campos ocultos".
- **Recolher** é independente em cada Visão. Selecionar um item recolhido em outra Visão expande, nela, só o caminho até ele. Recolher um ramo que contém a Seleção a passa para ele.
- Rolagem contínua e virtualizada, sem Lotes.
- Abre com o primeiro nível expandido. Linha recolhida mostra o resumo (`{3 chaves}`). Valor longo é cortado com reticências.

## Tabela

- **Segue a Seleção:** mostra o array de objetos mais próximo que a contém, ou o próprio array selecionado. Selecionar na Tabela uma célula com outro array de objetos não a troca por ele. Seleção fora de qualquer array mantém o último mostrado; sem nenhum, vale o primeiro array de objetos a partir da raiz.
- Aceita só arrays em que todos os itens são objetos. Nos demais, e em um array vazio, mostra "Selecione um array de objetos".
- Linhas virtualizadas, sem limite. Colunas na ordem da primeira aparição, com rolagem horizontal. As linhas seguem a ordem do Documento, sem ordenação por coluna, com a posição no array à esquerda, que não rola para o lado.
- A largura da coluna é a do maior valor, até 40 caracteres. Enquanto o array mostrado é o mesmo, ela só cresce.
- **Chave duplicada:** cada repetição no mesmo objeto tem a sua coluna, como `nome` e `nome (2)`. Editar uma não muda a outra. Na coluna de uma repetição, não se cria chave.
- **Células:** valor simples é editado com as regras de tipo do Diagrama. Célula com objeto ou array mostra o resumo e não edita.
- **Linhas:** inserir, apagar e mover, também com uma célula selecionada. A linha inserida é um objeto vazio. `Delete` em uma célula apaga só o Campo dela, e em uma célula ausente não faz nada. Renomear coluna e trocar tipo ficam no Diagrama e na Árvore.
- Clicar na linha seleciona o objeto; na célula, o **Campo**. As setas passam às células vizinhas, e antes da primeira coluna está a linha inteira. `Esc` passa da célula à linha, e dela a nada.
- A barra com as ações fica sempre no rodapé, para não cobrir células.
- O cursor do Texto marca a célula em que está, se o array dele é o mostrado. Ele não troca o array.
- **Chave ausente é diferente de `null`:** ausente aparece vazia e esmaecida. Editá-la, com `Enter`, e digitar um valor cria a chave no fim do objeto, com o tipo mais comum da coluna (texto, se empatar), em um passo do desfazer. Contam só os tipos que se digitam: texto, número e booleano. Sair sem digitar nada não cria a chave.

## Histórico

Tickets: [Fields, árvore e tabela](https://github.com/edalcin/openJSONeditor/issues/21), [busca](https://github.com/edalcin/openJSONeditor/issues/22).
