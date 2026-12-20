---
type: Research
title: Comportamento do editor do ToDiagram com JSON
description: O que está documentado, o que foi observado e o que ficou sem confirmação no editor do ToDiagram, como referência para as decisões da v1.
---

# Comportamento do editor do ToDiagram com JSON

Pesquisa do ticket [#2](https://github.com/edalcin/openJSONeditor/issues/2). Descreve o produto de referência; não decide nada sobre o openJSONeditor.

## Como ler

- **[D]** documentado: afirmação da documentação oficial, com link.
- **[O]** observado: visto em 2026-12-20 no [editor ao vivo](https://todiagram.com/editor), em Chrome no Windows, com JSON inventado em aba nova. A fonte de todo **[O]** é essa URL.
- **[?]** sem confirmação: não documentado e não testado, ou resultado ambíguo.

Cada comportamento observado foi testado uma ou poucas vezes, numa versão web que muda sem aviso. Os textos de teste grandes foram inseridos pela API do editor de texto da página, não digitados tecla a tecla. As edições no diagrama foram feitas com mouse e teclado.

## Achados principais

1. **Editar no diagrama reescreve o texto inteiro.** A saída tem indentação de 2 espaços e um item por linha. Perde comentários, altera números e escapes, remove chaves duplicadas e reordena chaves numéricas. [O]
2. **O diagrama parte do valor já interpretado, não do texto.** Por isso um inteiro grande aparece arredondado e de uma chave duplicada só aparece o último valor, antes de qualquer edição. [O]
3. **Com JSON inválido, o diagrama congela na última versão válida**, sem esmaecer, e qualquer edição nele é recusada com uma mensagem de erro. [D] [O]
4. **Um array em um campo não ganha nó próprio.** A linha `[n items]` liga direto a um nó por item, inclusive para itens simples. [O]
5. **O desfazer restaura o texto original exato**, com a formatação anterior. [O]
6. **Os nós não podem ser arrastados.** A posição vem só do layout automático. [O]

## Projeção

### Raiz

| Raiz | Diagrama | |
| --- | --- | --- |
| Objeto | Um nó com o nome da aba no cabeçalho (`Untitled-1`) e uma linha por campo | [O] |
| Array | Um nó com a linha `[n items]`, ligado a um nó por item. Todos os itens da raiz levam o nome da aba, sem índice | [O] |
| Texto, número ou `null` | Um nó com uma linha só, sem chave | [O] |
| `{}` | Canvas vazio, embora o documento conste como válido | [O] |
| `[]` | Um nó com `[0 items]` | [O] |
| Texto vazio | Volta a tela inicial com exemplos e atalhos para abrir arquivo | [O] |

### Objetos, arrays e aninhamento

- Campos simples são linhas do nó. Um campo com objeto ou array mostra a contagem, `{3 keys}` ou `[2 items]`, e liga-se ao que contém. [D: [JSON](https://todiagram.com/docs/formats/json)]
- A documentação diz que todo objeto e todo array vira um nó ([JSON](https://todiagram.com/docs/formats/json)). Na prática, um array que é valor de campo **não** tem nó: a conexão sai da linha e vai direto aos itens. Só têm nó o array raiz e os arrays dentro de arrays. [O]
- Array de primitivos gera **um nó por item**, com o valor numa linha sem chave. [O]
- Array misto segue a mesma regra por item: primitivo, objeto, array (`[2 items]`) e vazio (`{0 keys}`) viram um nó cada. [O]
- Objeto ou array vazio em um campo mostra `{0 keys}` ou `[0 items]` na linha, sem botão de recolher nem conexão. [O]
- O singular não é tratado no diagrama: aparece `{1 keys}` e `[1 items]`. A árvore escreve `{1 key}`. [O]

### Nome e cor dos nós

- Item de array leva a chave e o índice, como `orders[0]`. [D: [JSON](https://todiagram.com/docs/formats/json)]
- Em array dentro de array, o nome usa só o índice do pai imediato: o primeiro item do array na posição 2 se chama `2[0]`. O caminho completo não aparece. [O]
- Um objeto em campo leva a chave como nome, sem o nome do pai. Dois campos `det` de pais diferentes geram dois nós `det`. [O]
- O agrupamento por cor (*Color Grouping*) dá cor própria a cada ramo e vem ligado. Em JSON ele define a cor do cabeçalho e do texto do cabeçalho. [D: [temas](https://todiagram.com/docs/customize-theme)]
- Os itens de um mesmo array têm a mesma cor, e os dois nós `det` acima tiveram cores diferentes. [O] A regra exata de escolha da cor é desconhecida. [?]

### Valores

- Texto, número, `true`, `false` e `null` têm cores próprias, e um valor de cor mostra uma amostra. [D: [JSON](https://todiagram.com/docs/formats/json)]
- A amostra aparece em `#FF8800` e em `rgb(1,2,3)`, mas não no nome `red`. [O] `hsl()`, hexadecimal curto e com transparência não foram testados. [?]
- Textos aparecem sem aspas. Texto vazio deixa a linha só com a chave. [O]
- Um texto com `\n` aparece em várias linhas no nó. [O]
- Um texto longo quebra em linhas até uma largura máxima. Com cerca de 960 caracteres não houve corte, e o nó cresceu em altura. [O] Se existe corte em textos maiores é desconhecido. [?]
- `12345678901234567890` aparece como `12345678901234567000`, `1.50e3` como `1500` e `\u00e9` como `é`. [O]
- Uma URL aparece como texto comum no nó. [O] Se há clique com tecla modificadora em JSON é desconhecido. [?]

### Chaves duplicadas, ordem e sintaxe aceita

- Chaves duplicadas recebem um aviso no texto, mas o documento é válido. O diagrama mostra **uma** linha, na posição da primeira ocorrência e com o valor da última. [O]
- Chaves que são números inteiros (`"10"`, `"2"`) vão para o **início** do nó em ordem crescente, e não na ordem do texto. [O]
- Comentários `//` e `/* */` são aceitos. [D: [JSON](https://todiagram.com/docs/formats/json)] [O]
- Vírgula sobrando no fim é erro de sintaxe. [O]

### Disposição e câmera

- O fluxo vai da esquerda para a direita, e a conexão sai da linha do campo. [O]
- O comando de trocar a direção existe só para documentos ToDiagram e fluxogramas Mermaid. Documentos de dados mostram recolher tudo no lugar dele. [D: [editor](https://todiagram.com/docs/editor)]
- Arrastar a partir de um nó move o canvas inteiro. [O]
- Trocar o texto todo às vezes reenquadrou o diagrama e às vezes manteve a câmera. Uma edição pelo diagrama manteve o zoom, e uma inserção levou a vista até o novo campo. [O] A regra do reenquadramento é desconhecida. [?]

## Seleção e sincronização

- Clicar em um nó seleciona-o, destaca o trecho no texto e esmaece os nós sem relação. O pai também fica esmaecido; os nós abaixo do selecionado continuam nítidos. [O]
- Clicar em um campo muda a seleção e a barra para o campo, e o texto destaca o valor. `Esc` volta do campo ao nó e depois limpa a seleção. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)] [O]
- Pôr o cursor no texto leva a vista do diagrama ao nó correspondente, sem selecioná-lo. [O]
- A sincronização da seleção pode ser desligada em *Preferences > Sync selection with editor*. [D: [editor](https://todiagram.com/docs/editor)]
- A alteração do texto chega ao diagrama sem comando do usuário. [D: [editor](https://todiagram.com/docs/editor)] O tempo de espera depois da digitação não foi medido. [?]

### JSON inválido

- Um erro de sintaxe impede a atualização do diagrama. A marca na barra do texto fica vermelha e mostra o erro ao passar o mouse. [D: [JSON](https://todiagram.com/docs/formats/json)] [O]
- O diagrama continua mostrando a última versão válida, sem sinal visual de que está desatualizado. O botão *Fields* some e o de salvar na nuvem fica desabilitado. [O]
- Ainda é possível selecionar e abrir a edição em linha. Ao confirmar, a edição é recusada com o erro de sintaxe e **o texto não muda**. [O]

### Efeito da edição no diagrama sobre o texto

A documentação avisa que, em YAML, XML e CSV, a edição no canvas reescreve o documento e pode mudar comentários e formatação ([edição](https://todiagram.com/docs/editor/edit-on-diagram)). Ela não cita JSON. **Em JSON o mesmo aconteceu** [O]:

| No texto original | Depois de uma edição em outro campo |
| --- | --- |
| Indentação de 4 espaços, irregular ou tudo em uma linha | 2 espaços, um item por linha |
| `[1, 2]` em uma linha | Um item por linha |
| `// comentário` e `/* comentário */` | Removidos |
| `12345678901234567890` | `12345678901234567000` |
| `1.50e3` | `1500` |
| `"caf\u00e9 \/ x"` | `"café / x"` |
| `"dup"` duas vezes | Só uma, com o último valor |
| Ordem `"10"`, `"2"` no meio do objeto | `"2"`, `"10"` no início |

Não houve aviso antes nem depois da perda. [O]

## Edição no diagrama

### Edição em linha

- Duplo clique na chave ou no valor edita no próprio nó, com uma barra de tipos. `Enter` salva e `Esc` cancela. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)] [O]
- Ao editar a chave, `Enter` salva e passa para a edição do valor. [O]
- Renomear para uma chave existente é recusado com uma mensagem. Em seguida a edição passou para o valor do campo que já tinha aquele nome, o que parece defeito. [O]
- Digitar `abc` em um campo numérico grava o texto `"abc"`, sem aviso. [O] O caminho inverso, digitar um número em um campo de texto, não foi testado. [?]

### Barra do nó e do campo

- **Nó:** *Edit*, *Insert* (dentro, antes, depois) e *More* (copiar nó, ir para um nó ligado, focar o pai, abrir em nova aba, apagar). [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)] [O]
- **Campo:** tipo, *Insert* e *More* (editar campo, editar objeto, copiar valor, chave ou caminho, recolher, mover para cima ou para baixo, ocultar, focar o pai, abrir em nova aba, apagar). [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)] [O]
- O clique com o botão direito abre o mesmo menu. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)]
- *Edit* abre uma janela com uma visão estruturada em árvore e outra em código, o caminho do nó e os objetos e arrays ligados. Ela mostra um indicador de "salvo" em vez de um botão de confirmar. [O]
- O canto superior esquerdo do canvas mostra dicas de teclado conforme a seleção. [O]

### Troca de tipo

Tipos: texto, número, booleano, array, objeto e `null`. [O] Conversões testadas, todas sem aviso de perda [O]:

| De | Para | Resultado |
| --- | --- | --- |
| `1` | Array | `[1]` |
| `[1, 2]` | Objeto | `{"0": 1, "1": 2}` |
| `{"0": 1, "1": 2}` | Texto | `"{\"0\":1,\"1\":2}"` |
| `"dois"` | Número | `0` (o texto se perde) |

As demais combinações não foram testadas. [?]

### Inserir, mover e apagar

- Insere-se objeto, array ou valor. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)] Um valor novo entra **imediatamente** no texto como `"newValue": null`, com a chave aberta para edição. `Esc` cancela a digitação do nome, mas **não** remove o campo. [O]
- Em array, é o valor do novo item que abre para edição. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)]
- Mover é trocar a posição do campo dentro do nó, pelo menu, que fica aberto para repetir. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)] [O] A documentação não descreve mover um campo para outro objeto em JSON.
- `Delete` ou `Backspace` apaga a seleção, e um aviso oferece desfazer. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)] [O] Não há pedido de confirmação. [O]
- O topo do documento nunca é removido. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)]

### Seleção múltipla

- `Shift` com clique ou arraste seleciona vários nós. Para dados, a única ação em conjunto é apagar. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)]
- A página de [atalhos](https://todiagram.com/docs/keyboard-shortcuts) diz que selecionar vários nós só vale para ToDiagram e Mermaid, o que contradiz a página de edição. Com `Shift` e clique **funcionou em JSON**, inclusive apagar e desfazer. [O] `Ctrl+A` e a seleção por arraste não foram testados em JSON. [?]

### Desfazer

- Com o foco no canvas, `Ctrl+Z` desfaz a última mudança feita no diagrama e `Ctrl+Shift+Z` refaz. Se o usuário digitar no texto depois, as mudanças anteriores do diagrama só podem ser desfeitas pelo texto. [D: [edição](https://todiagram.com/docs/editor/edit-on-diagram)]
- Desfazer devolveu o texto original exato, com comentários e formatação. `Ctrl+Z` com o foco no texto também desfez uma edição feita no diagrama. [O]

## Recolher

- Cada campo com objeto ou array não vazio tem um botão redondo, e a barra inferior recolhe ou expande tudo. [D: [editor](https://todiagram.com/docs/editor)] [O]
- Recolher um array esconde todos os itens de uma vez e refaz o layout. O botão passa de `−` para `+`. [O]
- O nó do array raiz e os nós de array dentro de array não mostraram botão de recolher. [O]
- Mudar só um valor no texto **manteve** o ramo recolhido. Acrescentar um campo no texto **expandiu** tudo. [O] O efeito de uma edição estrutural feita pelo diagrama não foi testado. [?]

## Busca

- Procura chave, valor ou JSONPath, mostra a lista de resultados com contagem e navega com `Enter`, setas e `Shift+Enter`. Um sinal de mais marca os resultados em nós recolhidos. [D: [busca](https://todiagram.com/docs/editor/search)]
- Não diferencia maiúsculas e aceita trecho do valor: `uva` achou `Uva` e `Uva verde`. [O]
- Digitar destaca os resultados; `Enter` leva a vista ao resultado e **expande** o ramo recolhido. [O]
- O caminho só funcionou no formato com colchetes que o próprio editor exibe: `$['itens'][1]['nome']`. Não houve resultado para `$.itens[1].nome`, `$.itens[*].nome`, `$..nome` nem `itens[1]`. [O]
- A caixa guarda o termo anterior ao ser reaberta. [O]
- O texto tem busca própria com `Ctrl+F`, conforme o foco. [D: [busca](https://todiagram.com/docs/editor/search)]

## Visões e campos

### Fields

- Oculta campos só no diagrama, sem alterar o documento. O diálogo tem busca, marcar e desmarcar tudo e *Apply*; o botão mostra quantos estão ocultos. [D: [visões](https://todiagram.com/docs/editor/views)]
- A lista é plana, em ordem alfabética e **por nome de chave**: ocultar `nome` vale para todos os objetos. O diálogo avisa que marcar um campo também mostra os pais. [O]
- Ocultar um campo com objeto remove a linha e todos os nós abaixo dela. [O]
- A árvore continua mostrando os campos ocultos. [O]

### Árvore

- Várias visões podem ficar ligadas lado a lado; pelo menos uma permanece. [D: [visões](https://todiagram.com/docs/editor/views)]
- Permite editar valor, renomear chave, mudar tipo, copiar, inserir e apagar, com navegação por teclado. [D: [visões](https://todiagram.com/docs/editor/views)]
- Linhas recolhidas mostram um resumo do conteúdo, e valores longos são cortados com reticências. [O]

### Tabela

- Só para lista de objetos com valores simples, com limite de 250 linhas lidas. Visões sem encaixe ficam desabilitadas. [D: [visões](https://todiagram.com/docs/editor/views)]
- Clicar em uma linha abre a linha como objeto. A documentação não menciona edição na célula. [D: [visões](https://todiagram.com/docs/editor/views)]
- As colunas são a união das chaves dos objetos. Campo ausente e `null` aparecem igualmente como célula vazia. [O]
- Uma lista aninhada aparece como sugestão no menu de visões e abre em nova aba. [D: [visões](https://todiagram.com/docs/editor/views)]
- Diagrama e árvore dividem a parte de cima, e a tabela ocupa a de baixo. [O]

## JSON Schema

- O schema é colado em um diálogo ou gerado a partir do documento. Também é possível gerar dados de exemplo e resolver `$ref`. [D: [JSON Schema](https://todiagram.com/docs/editor/json-schema)]
- A validação ocorre durante a digitação. O botão fica amarelo e lista os erros ao passar o mouse. [D: [JSON Schema](https://todiagram.com/docs/editor/json-schema)] [O]
- Erro de schema não bloqueia o diagrama: o documento continua válido, o texto recebe sublinhado e o campo com erro fica vermelho no nó. [O] Outros campos também ficaram vermelhos no teste, sem explicação clara. [?]
- O schema faz parte do documento e é salvo com ele na nuvem. [D: [JSON Schema](https://todiagram.com/docs/editor/json-schema)] O que acontece com ele ao baixar o arquivo `.json` não está documentado. [?]
- Versões aceitas do padrão, `$ref` remoto e uso de `$schema` do próprio documento não estão documentados. [?]

## Temas

- Oito temas prontos, quatro claros e quatro escuros. Escolher um tema escuro muda o editor todo para escuro; não há outro controle de claro/escuro descrito. [D: [temas](https://todiagram.com/docs/customize-theme)]
- As cores editáveis são: fundo e cabeçalho do nó; linha e rótulo da conexão; texto, chave, número, verdadeiro, falso, nulo e texto do cabeçalho. A mudança é imediata. [D: [temas](https://todiagram.com/docs/customize-theme)]
- O tema pode ser exportado e importado como JSON com as seções `NODE`, `EDGE` e `TEXT`. Aceita arquivo parcial e, opcionalmente, `base` com o modo. Arquivo inválido é recusado sem mudar nada. [D: [temas](https://todiagram.com/docs/customize-theme)]

## Exportação

- PNG, JPEG e SVG, com fundo transparente por padrão nos formatos que permitem, cor de fundo opcional em PNG e JPEG, e cópia para a área de transferência. SVG não tem opções. [D: [exportação](https://todiagram.com/docs/editor/export)]
- A escala de 2 ou 3 vezes é do plano pago. [D: [exportação](https://todiagram.com/docs/editor/export)]
- Se a imagem inclui ramos recolhidos, campos ocultos ou o realce da busca, não está documentado e não foi testado. [?]

## Arquivos e abas

- Cada aba é um documento, com selo do formato e um ponto para mudanças não salvas. Há renomear, fechar outras, fechar todas e fechar salvas. [D: [editor](https://todiagram.com/docs/editor)]
- Fechar uma aba com mudanças pergunta: cancelar, não salvar ou salvar. [O]
- Abre por menu, por URL ou soltando o arquivo no editor. [D: [editor](https://todiagram.com/docs/editor)]
- Na versão instalada, o arquivo aberto pelo sistema fica ligado ao disco e `Ctrl+S` grava nele. Ela não funciona sem internet. [D: [app de desktop](https://todiagram.com/docs/desktop-app)]
- Um `.json` com um objeto ou array por linha abre como JSON Lines. [D: [JSON](https://todiagram.com/docs/formats/json)]
- O plano gratuito limita o tamanho do diagrama, sem publicar o número; os pagos dependem do computador. Documento salvo na nuvem vai até 5 MB. [D: [planos](https://todiagram.com/docs/plans)]
- Restaurar abas não salvas depois de recarregar e reagir a mudança externa do arquivo não foram testados. [?]

## Atalhos

Todos em [atalhos](https://todiagram.com/docs/keyboard-shortcuts) [D]. O efeito depende do foco:

| Ação | Atalho |
| --- | --- |
| Abrir arquivo | `Ctrl+O` |
| Buscar no diagrama ou no texto, conforme o foco | `Ctrl+F` |
| Exportar imagem (canvas) ou baixar/salvar o documento (texto) | `Ctrl+S` |
| Fechar todas as abas menos a ativa | `Ctrl+Alt+K` |
| Centralizar o primeiro nó; enquadrar tudo | `Shift+1`; `Shift+2` |
| Zoom | `Ctrl` ou `Shift` com `+` e `-` |
| Desfazer; refazer | `Ctrl+Z`; `Ctrl+Shift+Z` ou `Ctrl+Y` |
| Apagar a seleção | `Delete` ou `Backspace` |
| Voltar do campo ao nó e limpar a seleção | `Esc` |
| Árvore: navegar, expandir, editar, renomear | Setas, `Home`, `End`, `Enter`, `F2` |

## Sem confirmação

- Regra das cores dos ramos e do reenquadramento automático.
- Limite de exibição para textos muito longos e para arrays grandes; desempenho com arquivos grandes.
- Intervalo entre digitar e atualizar o diagrama.
- Conversões de tipo fora das quatro testadas e digitação de número em campo de texto.
- Recolhimento depois de edição estrutural pelo diagrama.
- Conteúdo da imagem exportada com ramos recolhidos ou campos ocultos.
- Versões de JSON Schema e destino do schema ao salvar um `.json`.
- Restauração de abas e mudança externa do arquivo.

## Perguntas em aberto para os tickets de decisão

**[#4](https://github.com/edalcin/openJSONeditor/issues/4) e [#12](https://github.com/edalcin/openJSONeditor/issues/12), modelo do documento e sincronização**

- A edição no diagrama deve preservar a formatação, os comentários e os números, ao contrário do ToDiagram?
- Com o texto inválido, o diagrama congelado deve indicar que está desatualizado? A edição nele deve ficar bloqueada já na seleção?
- O desfazer deve ser único para texto e diagrama?

**[#7](https://github.com/edalcin/openJSONeditor/issues/7), arquivos aceitos**

- Comentários são aceitos? E vírgula sobrando?
- O que fazer com inteiros além da precisão de ponto flutuante?

**[#13](https://github.com/edalcin/openJSONeditor/issues/13), projeção**

- Array de primitivos deve gerar um nó por item ou ficar em um nó só?
- Chaves duplicadas devem aparecer todas? A ordem do texto deve valer sempre?
- O que mostrar para a raiz `{}`, que no ToDiagram deixa o canvas vazio e sem onde inserir?
- Itens do array raiz devem mostrar o índice? Arrays aninhados devem mostrar mais do que `2[0]`?
- O nó raiz deve levar o nome do arquivo?

**[#14](https://github.com/edalcin/openJSONeditor/issues/14), layout**

- Textos muito longos devem ser cortados no nó?
- Em quais mudanças a câmera deve se mover sozinha?

**[#15](https://github.com/edalcin/openJSONeditor/issues/15), edição no diagrama**

- Trocas de tipo com perda, como `"dois"` para `0`, devem avisar?
- `Esc` logo após inserir deve desfazer a inserção?
- Valor incompatível com o tipo do campo deve mudar o tipo, como no ToDiagram, ou ser recusado?
- O estado de recolhimento deve sobreviver a mudanças estruturais?

**[#16](https://github.com/edalcin/openJSONeditor/issues/16), JSON Schema**

- Onde guardar a ligação entre schema e documento, se o arquivo é só `.json`?
- Os erros de schema devem aparecer também nos nós?

**Ainda sem ticket próprio**

- A busca deve aceitar JSONPath de verdade, com `$.a[1].b` e curingas, ou só o caminho exato?
- Ocultar campos deve valer por nome de chave, como no ToDiagram, ou por caminho?
- A exportação deve seguir o que está visível no canvas?
