---
type: Specification
title: Busca
description: Busca e substituição no Texto e busca de Campos nas Visões por trecho ou caminho.
tags: [especificacao, marco-1, busca]
---

# Busca

`Ctrl+F` abre a busca do painel com foco. Sem foco em nenhum, abre a do último usado. Sem **Diagrama**, por causa dos [limites de tamanho](./documento.md#limites-de-tamanho), só existe a do **Texto**.

## No Texto

- Barra no alto do Texto, com a caixa, "Diferenciar maiúsculas", "Palavra inteira", "Mostrar a substituição", a contagem, "Resultado anterior", "Próximo resultado" e "Fechar". A procura é a do editor do GPUI Kit, sem expressão regular.
- Abre com o trecho selecionado no Texto ou, sem ele, com o último termo da aba.
- Limitação aceita: ao ignorar maiúsculas, só trata letras ASCII (`ação` não acha `AÇÃO`).
- `Ctrl+H` substitui um ou todos, cada comando em um só passo do desfazer. Só o Texto substitui.
- Funciona normalmente com **Erro**.

## Nas Visões

É uma busca só, com o mesmo termo e os mesmos resultados. O painel abre na **Visão** com foco, e os resultados são destacados em todas as ligadas.

### Comparação

- Sem opções: qualquer trecho, em chaves e valores juntos, sem diferenciar maiúsculas nem acentos (`acao` acha `Ação`).
- Índices de array não são achados por trecho, só por caminho. Quebras de linha e tabulações no valor valem como espaço.
- Termo começado por `$` é um caminho: aceita ponto, colchetes, índice, curinga (`$.itens[*].nome`) e qualquer profundidade (`$..nome`), inclusive o formato de "Copiar caminho". Sem filtros, fatias, uniões nem funções. Caminho incompleto ou inválido mostra "Caminho inválido".
- No caminho, os nomes são comparados exatamente, com maiúsculas e acentos. Depois do ponto, valem também nomes que o JSONPath só aceita entre colchetes, como `$.dwc:genus` e `$.@id`. Índice negativo conta do fim (`$.itens[-1]`).
- Compara o valor como o Diagrama o mostra (escapes decodificados, números como escritos), por inteiro mesmo se cortado na tela. Resumos como `{3 chaves}` não contam. Cada **Campo** conta uma vez.

### Resultados

- Painel no alto da Visão, com a caixa, a contagem, "Resultado anterior", "Próximo resultado", "Fechar" e a lista. Um resultado nunca fica atrás dele: na **Árvore** e na **Tabela**, as linhas começam abaixo do painel. Na Tabela, que costuma ser baixa, a lista mostra dois resultados por vez.
- Lista rolável com contagem ("3 de 27"), caminho e valor, na ordem do **Documento**. O caminho aparece com pontos (`$.itens[1].nome`), e o longo perde o começo. Clicar vai direto ao resultado.
- O resultado tem fundo amarelo e uma faixa na borda esquerda. No Diagrama visto de longe, quando o texto não é desenhado, sobra uma marca.
- Digitar só destaca, com a procura em segundo plano. A vista se move no primeiro `Enter`, para o primeiro resultado depois da **Seleção**. No fim, dá a volta.
- O Campo recolhido, a linha do **Lote** ou a dos **Campos ocultos** mostra quantos resultados esconde, e a célula da Tabela com objeto ou array também. Ir até um resultado abre só o caminho até ele, que continua aberto depois.
- Um **Campo oculto** aparece na lista com uma marca. Ir até ele o destaca no Texto e leva ao **Nó** pai, à linha "N Campos ocultos".
- Ir até um resultado o seleciona, e o Texto acompanha. Com a busca aberta, nada esmaece. `Esc`, na caixa ou na Visão, fecha a busca e mantém o Campo selecionado.
- Se o Documento muda com a busca aberta, os resultados se atualizam, e o atual é mantido se ainda existir.
- O termo é guardado por aba até fechá-la e vem selecionado ao reabrir a caixa. Não vai para o perfil.

### Com Erro

- Procura e seleciona na última versão válida, congelada. A faixa "Desatualizado" serve de aviso.
- O Texto acompanha, com a posição corrigida pelas edições feitas desde essa versão. Se o trecho foi apagado, o Texto fica parado.

## Histórico

Ticket: [busca](https://github.com/edalcin/openJSONeditor/issues/22).
