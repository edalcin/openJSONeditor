---
type: Specification
title: Seleção e edição no Diagrama
description: Seleção sincronizada com o Texto, edição no lugar, troca de tipo, inserir, mover, copiar, apagar e navegar.
tags: [especificacao, marco-1, edicao]
---

# Seleção e edição no Diagrama

Teclas em [Acessibilidade e atalhos](./acessibilidade-e-atalhos.md#atalhos).

## Seleção

- Clicar seleciona um **Nó** ou um **Campo**. Os ramos sem relação esmaecem; os ancestrais até o **Nó raiz** e a subárvore ficam nítidos. O **Texto** destaca o trecho e rola até ele.
- `Esc` sobe do Campo para o Nó e depois limpa a **Seleção**.
- **Do Texto para o Diagrama:** o cursor no Texto leva a vista ao Nó correspondente e marca levemente o Campo sob o cursor, sem selecionar nem esmaecer. A vista só se move quando o cursor muda de Nó. No espaço antes de um item, como a indentação, vale o item. Um Campo recolhido continua recolhido, e a marca fica nele. Uma [preferência](./configuracoes.md#configurações) desliga isso.
- **Várias:** `Shift+clique` soma Nós ou Campos. A única ação em conjunto é apagar, em um só passo do desfazer. Com vários selecionados, nada esmaece.

## Ações

Uma barra flutuante junto à Seleção traz as ações mais usadas, em tamanho fixo em qualquer zoom. Ela fica à direita do Nó, na altura da linha selecionada; sem espaço ali, acima ou abaixo da linha. Só mostra os botões que servem para a Seleção, e some com vários selecionados. O botão direito abre um menu com todas as ações e seus atalhos. Ele seleciona o que está sob o ponteiro, mas mantém uma Seleção múltipla que já o contém. Com um menu aberto, só valem as teclas do próprio menu: nenhuma age no Diagrama por trás dele.

## Edição no lugar

- Duplo clique na chave ou no valor. Com o Campo selecionado, `F2` edita a chave e `Enter` edita o valor.
- `Enter` na chave confirma e passa ao valor. `Enter` no valor confirma. `Esc` cancela. Um clique fora também confirma, mas descarta o que não pode ser gravado.
- Um texto com metade de um par substituto (`\ud800`) não é editável no Diagrama, porque ela se perderia. Ele é editado no Texto.
- **O tipo se mantém.** Texto ganha aspas e escapes automáticos. Em número, só um número JSON válido é aceito, gravado como foi digitado; se for inválido, o erro aparece no próprio Campo e a edição não confirma.
- **Texto longo:** a caixa cresce até cerca de 10 linhas e depois rola, sobrepondo os Campos de baixo sem refazer o layout. Perto da borda de baixo, ela cresce para cima. `Shift+Enter` insere uma quebra de linha, gravada como `\n`.
- **Chaves:** uma chave igual a outra do mesmo objeto é recusada, com mensagem no Campo e a edição aberta. A chave vazia `""` é aceita. Duplicadas vindas do Texto são preservadas, e uma delas pode ser renomeada para um nome livre. O índice de um item em **Nó de lista** não é editável.

## Troca de tipo

- **Sem perda,** converte direto: `"42"` vira `42`, `true` vira `"true"`.
- **Valor vazio** (`null`, `""`, `{}` e `[]`) vira o padrão do novo tipo, sem aviso: não há o que perder. O texto `"null"` vira `null`.
- **Com perda,** o valor vira o padrão do novo tipo (`""`, `0`, `false`, `null`, `{}`, `[]`), e um aviso não bloqueante diz o que se perdeu e oferece "Desfazer". Ele some em 5 segundos, na próxima mudança do Texto ou ao trocar de aba.
- **Objeto para array** mantém os valores em ordem e perde as chaves, com aviso.
- Entre objeto e array, os comentários ficam, e o que estava recolhido continua assim.
- Também vale com um Nó selecionado. Se ele deixa de existir, a Seleção passa ao Campo do mesmo valor.
- **Array para objeto** usa as chaves `"0"`, `"1"`, … sem perda.

## Inserir

- Dentro do Nó, antes ou depois do Campo: valor, objeto ou array. Com um Nó, ou com um Campo de objeto ou array, há também "Inserir no fim" dele.
- `Insert` e o botão "+" da barra inserem um valor depois do Campo ou, com um Nó selecionado, no fim dele.
- Surge uma linha provisória, só no Diagrama, com a chave em edição (num array, o valor).
- Ela só entra no Texto ao confirmar, como um passo do desfazer. `Esc` ou um clique no Texto a descartam sem deixar rastro. Um clique em outro ponto do Diagrama confirma o que foi digitado e descarta a linha intocada.
- O tipo do valor vem do que foi digitado: número, `true`, `false` e `null` entram como tais, e o resto vira texto. Aspas forçam o texto: `"42"`.
- O item inserido fica selecionado. Se ele está além do Lote mostrado, os Lotes até ele se abrem.
- Em um Documento sem valor, o Diagrama oferece "Começar com objeto" e "Começar com array". Os comentários ficam.

## Mover

Só para cima ou para baixo no mesmo Nó, por teclado ou menu. Não há arrastar nem mover entre Nós. Os [comentários do Campo](./documento.md#comentários) vão junto. O movimento para na borda do Lote mostrado. O Campo troca de lugar com o vizinho que aparece, e os [Campos ocultos](./visoes.md#fields) entre os dois ficam onde estão. A [Árvore](./visoes.md#árvore), que os mostra, troca com o vizinho de fato. Na [Tabela](./visoes.md#tabela), o que se move é a linha. Desfazer e refazer mantêm a Seleção e o que estava recolhido no mesmo Campo.

## Copiar

- Copia o Campo ou o Nó como JSON, o valor, a chave ou o caminho. `Ctrl+C` copia o JSON.
- O JSON sai como está escrito no Texto. "Valor" existe só para valores simples e copia um texto sem aspas nem escapes.
- O caminho é o JSONPath normalizado do RFC 9535, sempre com colchetes: `$['itens'][1]['nome']`. Ele não é oferecido se uma chave tem metade de um par substituto.
- Não há recortar, colar nem duplicar no Diagrama; colar se faz no Texto.

## Apagar

- Sem confirmação. Um aviso não bloqueante diz o que saiu ("Nó "det" e 12 Campos removidos") e oferece "Desfazer".
- A Seleção passa ao vizinho ou, sem vizinho, ao Nó.
- O Nó raiz não pode ser apagado.
- Os [comentários do Campo](./documento.md#comentários) saem junto.

## Navegação por teclado

- `↑` e `↓` passam ao Campo anterior ou seguinte; `→` entra no Nó ligado ao Campo; `←` volta ao Campo pai. A vista acompanha. Ao fim de um Nó de array, `↑` e `↓` passam ao Nó vizinho do mesmo array. Em um Campo recolhido, `→` o expande.
- Sem Seleção, as setas movem o canvas, e `Enter` seleciona o Campo em que está o cursor do Texto ou, fora de um Campo, o Nó.
- O canto do canvas mostra dicas de teclado conforme a Seleção.

## Com Erro no Texto

Seleção, navegação e cópia funcionam. As ações de edição aparecem desabilitadas, com a dica "Corrija o Erro na linha N".

## Fora da v1

Do menu do ToDiagram, ficam de fora a janela de edição estruturada, "abrir em nova aba" e "ir para Nó ligado".

## Histórico

Ticket: [interações de edição](https://github.com/edalcin/openJSONeditor/issues/15).
