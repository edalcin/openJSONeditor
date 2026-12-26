---
type: Specification
title: Documento e sincronização
description: Arquivos aceitos, limites de tamanho, análise do Texto, edição sem perda, congelamento com Erro e desfazer.
tags: [especificacao, marco-1, documento]
---

# Documento e sincronização

## Conteúdo aceito

| Assunto | Regra |
|---|---|
| Sintaxe | JSON, comentários (`//` e `/* */`) e vírgulas finais. Tudo é preservado ao editar. Um **Aviso** discreto informa que o **Documento** não é JSON estrito. O editor nunca insere comentário nem vírgula final por conta própria. |
| Chaves duplicadas | O Documento é válido. O **Diagrama** mostra todas as ocorrências, na ordem do **Texto**, editáveis e com Aviso. |
| Números | Guardados, exibidos e gravados como foram escritos: `1.10` nunca vira `1.1`, e nenhum número passa por `f64`. Há Aviso quando ler o número como `f64` e escrevê-lo de novo mudaria seu valor (`1234567890123456789`, `1E400`). |
| Codificação | UTF-8 com ou sem BOM e UTF-16 com BOM. Salva na codificação e com o BOM originais. Outra codificação não abre, e a mensagem explica o motivo. Nenhum byte é trocado em silêncio. |
| Fins de linha | Preservados, mesmo misturados. Linha nova copia o estilo vizinho. |
| Documento novo | `{}`, em UTF-8 sem BOM, com LF. |
| Texto vazio | Vazio, ou só com espaços e comentários, não é **Erro**. O **Nó raiz** mostra "Documento vazio" e ações para começar com objeto ou array, que escrevem `{}` ou `[]`. Salvar assim gera Aviso. |

## Limites de tamanho

| Faixa | Comportamento |
|---|---|
| Até 5 MB e até 50 mil **Nós** | Edição fluida, com Texto e Diagrama. |
| Acima de um desses limites, até 512 MB | Abre só o Texto, editável. O Diagrama fica desligado, com aviso e a ação "Gerar mesmo assim", sem garantia de fluidez. Se o limite for cruzado durante a edição, o Diagrama continua ligado e só aparece o aviso. |
| Acima de 50 MB, até 512 MB | Como na faixa anterior, e o Texto fica sem cores, para economizar memória. |
| Acima de 512 MB | Não abre. A mensagem informa o limite. |
| Mais de 512 níveis de aninhamento | Abre só o Texto, com aviso e sem opção de gerar o Diagrama. |

## Sincronização

- O **Texto** é a fonte única. A cada mudança ele é reanalisado, fora da thread da interface, e o Diagrama é recalculado. Análises atrasadas são descartadas.
- Com o Texto válido, o Diagrama atualiza assim que a análise termina.
- Cada ação no Diagrama troca só o trecho afetado do Texto. Nada fora dele muda.

### Com Erro

- O Diagrama congela na última versão válida, esmaecido, com a faixa "Desatualizado: Erro na linha N", que leva ao Erro no Texto.
- O esmaecimento e a faixa só aparecem depois de cerca de 0,5 s sem digitar.
- O congelamento bloqueia só a edição pelo Diagrama. Seleção, navegação, **Recolher**, busca, cópia e exportação continuam.
- Arquivo que já abre com Erro mostra o Nó raiz vazio com a faixa.

### Erros e Avisos na barra de estado

- Com **Erro**, mostra a linha e o motivo. O clique seleciona o trecho no Texto e leva o foco até ele. A análise para no primeiro Erro, e um Documento com Erro não mostra **Avisos**.
- Com Avisos, mostra um de cada vez, com a linha, o motivo e a contagem. O clique vai até o Aviso mostrado e, se ele já está selecionado, até o próximo.
- Comentários e vírgulas finais geram um só Aviso por Documento. Cada repetição de uma chave no mesmo objeto gera um, comparada já sem escapes: `"a"` e `"\u0061"` são a mesma chave.
- Um objeto, array ou comentário sem fechamento é apontado na sua abertura.
- Um Erro novo só aparece depois de cerca de 0,5 s sem digitar. A correção aparece assim que a análise termina.
- Sem Erro nem Aviso, mostra "JSON válido" ou "Documento vazio". As mudanças são anunciadas ao leitor de tela.

### Corrigir um Erro

- A pedido, com uma só exceção automática, a vírgula ao teclar `Enter`. Quando o **Erro** tem um só conserto razoável, a barra de estado mostra o botão "Corrigir" ao lado dele, com o atalho `Ctrl+.`.
- Têm conserto: vírgula faltando entre itens, dois-pontos faltando depois da chave, vírgula repetida e palavras do Python (`True`, `False` e `None`).
- Não têm: aspas sem fechamento e objeto ou array aberto, porque o lugar de fechar seria um palpite. Também não têm os casos com mais de uma leitura, como `{"a" "b": 1}` e aspas soltas dentro de um texto. O Erro continua só apontado.
- **Vírgula ao teclar `Enter`:** com o cursor logo depois de um valor completo e outro item em seguida no mesmo objeto ou array, a vírgula que falta entra antes da quebra de linha. Não entra depois do último item, dentro de texto ou comentário, nem se já houver vírgula. A vírgula e a quebra são um só passo do desfazer. Só vale quando ela é o primeiro Erro do Texto, com um só cursor e até 5 MB.
- Cada correção conserta só o Erro mostrado, leva o cursor até o conserto, troca só o trecho necessário e é um passo do desfazer. Se surgir outro Erro, ele aparece em seguida.

### Identidade do Nó

- Um Nó é identificado pelo caminho no Documento, com o número da ocorrência quando a chave é duplicada.
- Cada edição remapeia os caminhos: com exatidão nas ações do Diagrama (inserir no índice k desloca os seguintes, renomear troca a chave) e pela posição do trecho alterado nas edições do Texto. Sem mapeamento possível, vale o caminho puro.
- Assim se conservam Recolher, **Seleção** e **Lotes** abertos.

## Formatação do trecho novo

- Imita os vizinhos: recuo (tabs ou espaços, e a largura) e CRLF ou LF.
- Objeto escrito em uma linha continua em uma linha.
- Vírgula final só se o objeto ou array já a usa.
- Sem vizinhos, vale o estilo predominante no Documento e, por último, 2 espaços.

## Comentários

- O comentário logo acima do **Campo**, sem linha em branco entre eles, e o do fim da linha pertencem ao Campo: são movidos e apagados com ele.
- Comentários separados por linha em branco ficam no lugar.

## Desfazer

- Um histórico único por Documento, só de mudanças no Texto, guardado pelo editor do GPUI Kit, com até 1000 passos.
- Cada ação no Diagrama é um passo. Digitação contínua é agrupada. Uma recarga do disco é um passo.
- `Ctrl+Z` age igual com o foco em qualquer painel e rola todos até o trecho afetado.
- Recolher, Seleção e Lotes ficam fora do histórico.
- O histórico não é restaurado entre sessões.

## Histórico

Tickets: [arquivos aceitos](https://github.com/edalcin/openJSONeditor/issues/7), [modelo do documento](https://github.com/edalcin/openJSONeditor/issues/12), [arquitetura](https://github.com/edalcin/openJSONeditor/issues/24).
