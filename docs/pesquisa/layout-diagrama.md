---
type: Research
title: Algoritmos de layout para o diagrama
description: Algoritmos, crates em Rust, traçado de conexões, estabilidade visual e medições de tempo para dispor o diagrama de JSON da esquerda para a direita, com riscos e perguntas abertas.
---

# Algoritmos de layout para o diagrama

Pesquisa do ticket [#5](https://github.com/edalcin/openJSONeditor/issues/5), feita em 2026-12-20. Reúne fatos e riscos; não escolhe uma solução.

## Resumo

- **Calcular posições não é o gargalo.** Um layout de árvore próprio levou cerca de 2 ms com 50 mil nós e 11 ms com 200 mil, para uma meta de 500 ms **[E]**. Medir o texto de cada nó e desenhar não foram medidos.
- **JSON é um caso fácil.** A árvore já traz as camadas (a profundidade) e a ordem (a do Texto). O layout em camadas para grafos gerais resolve problemas que não existem aqui, custa centenas de vezes mais e, nos crates em que a ordem foi conferida, trocou a ordem dos itens **[E]**.
- **Nenhum crate examinado entrega o conjunto pronto.** `tidy-tree` e `graphlay` calculam posições corretas e rápidas, mas não ligam a conexão à linha do Campo. Uma implementação própria coube em cerca de 80 linhas densas, sem dependências.
- **O salto visual depende mais da regra de alinhamento que do algoritmo.** Com o pai centralizado nos filhos, recolher um Campo desloca o próprio nó clicado. Com o pai alinhado ao topo e uma faixa vertical por subárvore, ele não se moveu em nenhum dos testes **[E]**.
- **A altura é o problema dos arrays grandes.** 50 mil nós geram um diagrama de 3 a 8 milhões de pixels de altura **[E]**. Isso afeta precisão numérica, "enquadrar tudo" e navegação, com qualquer algoritmo.

## Como ler

- **[E]**: medido ou testado aqui, com código descartável descrito em [Experimentos](#experimentos).
- Com link: documentado na fonte.
- "Dedução": raciocínio nosso, sem fonte externa.

"Altura" é o eixo vertical da tela. Os artigos descrevem árvores de cima para baixo; aqui os eixos estão trocados.

## Famílias de algoritmo

| Família | Como funciona | Tempo | Nós de tamanho variável | Serve para JSON? |
|---|---|---|---|---|
| A. Faixas | Cada subárvore reserva uma faixa vertical só sua | O(n) | Sim | Sim. Mais simples e mais alto |
| B. Contorno com colunas | Reingold-Tilford: subárvores vizinhas se encaixam pelo contorno; nós de mesma profundidade começam no mesmo x | O(n), com a correção de [Buchheim et al.](https://link.springer.com/chapter/10.1007/3-540-36151-0_32) | Sim, com a largura da coluna igual à do nó mais largo | Sim |
| C. Contorno livre | Igual a B, mas o filho fica a uma distância fixa do pai | O(n), em [van der Ploeg](https://ir.cwi.nl/pub/21856/21856B.pdf) | Sim, é o objetivo do artigo | Sim |
| D. Camadas (Sugiyama) | Define camadas, reduz cruzamentos e calcula coordenadas para qualquer grafo dirigido | Clássico: O(V·E·log E); melhorado: O((V+E) log E) ([Eiglsperger et al.](https://link.springer.com/chapter/10.1007/978-3-540-31843-9_17)) | Depende da implementação | Funciona, com trabalho desnecessário |

Detalhes que pesam:

- O algoritmo original de Walker, para pais com muitos filhos, é quadrático; [Buchheim et al.](https://link.springer.com/chapter/10.1007/3-540-36151-0_32) mostram isso e dão a versão linear. É a usada no [`d3.tree`](https://d3js.org/d3-hierarchy/tree).
- Aplicar a técnica de Buchheim ao caso livre volta a ser O(n²); [van der Ploeg](https://ir.cwi.nl/pub/21856/21856B.pdf) corrige. O artigo também cobre B, pois aceita posições dadas no eixo da profundidade.
- **O artigo de van der Ploeg tem um defeito conhecido.** O [código dos autores](https://github.com/cwi-swat/non-layered-tidy-trees) traz a correção: sempre mover a subárvore no primeiro par do contorno, mesmo que a distância seja negativa. Quem implementar só pelo artigo herda o problema.
- Em D, cada fase tem seu custo. A de coordenadas pode ser linear ([Brandes e Köpf](https://link.springer.com/chapter/10.1007/3-540-45848-4_3)), mas há uma [errata de 2020](https://arxiv.org/abs/2008.01252) com duas falhas no algoritmo.
- Dedução: em uma árvore, toda conexão liga colunas vizinhas e a ordem dos filhos é fixa. Não há camada a escolher, vértice fictício a criar nem cruzamento de nós a reduzir.

## Medições dos algoritmos [E]

Implementação própria, mediana de 31 execuções (15 com 200 mil nós). Inclui alocação; não inclui ler o JSON, medir texto nem desenhar. Nenhum dos 60 resultados teve caixas sobrepostas.

| Forma da árvore | Nós | Faixas (A) | Colunas (B) | Livre (C) |
|---|---:|---:|---:|---:|
| Array de registros (objeto, subobjeto, lista de 3) | 10 mil | 0,2 ms | 0,4 ms | 0,3 ms |
| | 50 mil | 0,7 ms | 1,4 ms | 1,7 ms |
| | 200 mil | 2,6 ms | 6,0 ms | 7,4 ms |
| Array raiz plano, todos os nós no primeiro nível | 10 mil | 0,2 ms | 0,3 ms | 0,3 ms |
| | 50 mil | 0,7 ms | 1,5 ms | 1,6 ms |
| | 200 mil | 2,4 ms | 5,7 ms | 6,4 ms |
| Aleatória, com campos e arrays misturados | 10 mil | 0,2 ms | 0,3 ms | 0,4 ms |
| | 50 mil | 0,9 ms | 1,9 ms | 2,3 ms |
| | 200 mil | 5,1 ms | 10,5 ms | 14,5 ms |
| Profunda, ramos de 511 níveis | 10 mil | 0,1 ms | 0,2 ms | 0,2 ms |
| | 50 mil | 0,5 ms | 1,2 ms | 1,6 ms |
| | 200 mil | 2,8 ms | 5,5 ms | 6,8 ms |

Tamanho do diagrama com 50 mil nós, largura × altura em pixels:

| Forma | Faixas (A) | Colunas (B) | Livre (C) |
|---|---:|---:|---:|
| Registros | 1.187 × 3.439.640 | 1.187 × 3.439.640 | 1.187 × 3.438.286 |
| Plano | 748 × 7.608.436 | 748 × 7.608.436 | 748 × 7.608.436 |
| Aleatória | 9.905 × 5.748.768 | 9.905 × 2.965.207 | 8.010 × 4.217.921 |
| Profunda | 223.628 × 16.056 | 223.628 × 16.056 | 167.991 × 16.056 |

- O contorno só economizou altura na árvore aleatória: metade da altura das faixas. Em arrays de registros iguais ou planos não houve ganho relevante.
- O layout livre foi mais estreito, porém 42% mais **alto** que o de colunas na árvore aleatória. Com larguras variadas, nós de profundidades diferentes passam a se cruzar no eixo horizontal e precisam ser afastados. "Livre" nem sempre significa "mais compacto".
- Como o recálculo completo é tão barato, o ganho de um layout incremental é pequeno neste tamanho.

## Crates em Rust

Versões, datas e licenças: API do [crates.io](https://crates.io), consultada em 2026-12-20. "Dep." conta os crates em uso normal, incluindo o próprio **[E]**.

| Crate | Versão (data) | Licença | Método | Dep. | 50 mil nós, registros / plano / aleatória **[E]** |
|---|---|---|---|---:|---:|
| [`tidy-tree`](https://crates.io/crates/tidy-tree) | 0.1.0 (2023-05-19) | MIT | Faixas, colunas e livre | 16 | 13 / 11 / 21 ms |
| [`graphlay`](https://crates.io/crates/graphlay), módulo `tree` | 0.5.0 (2026-11-27) | MIT ou Apache-2.0 | Colunas | 9 | 17 / 13 / 16 ms |
| [`reingold-tilford`](https://crates.io/crates/reingold-tilford) | 1.0.0 (2019-02-03) | MIT | Colunas | 3 | mais de 30 s / 14 / 78 ms |
| [`elk-layout`](https://crates.io/crates/elk-layout), Mr. Tree | 0.12.7 (2026-12-09) | EPL-2.0 ou GPL-3.0+ | Árvore | 48 | 685 / 1.023 / 807 ms |
| `elk-layout`, Layered | idem | idem | Camadas | 48 | 3.061 / mais de 20 s / 1.867 ms |
| [`dugong`](https://crates.io/crates/dugong) | 0.13.1 (2026-12-19) | MIT ou Apache-2.0 | Camadas, porte do dagre | 5 | 677 / 680 / 724 ms |
| [`rust-sugiyama`](https://crates.io/crates/rust-sugiyama) | 0.4.0 (2025-09-21) | MIT | Camadas | 9 | estouro de pilha já com 10 mil, nas duas primeiras formas / mais de 20 s |
| [`layout-rs`](https://crates.io/crates/layout-rs) | 0.1.3 (2025-04-24) | MIT | Camadas | 1 | mais de 20 s já com 10 mil |
| Implementação própria | — | — | A, B e C | 0 | 1,4 / 1,5 / 1,9 ms (B) |

Os tempos de `tidy-tree` e `graphlay` incluem montar a estrutura deles. Nos crates do ELK incluem a conversão do JSON de entrada e saída. Os demais medem só o layout.

### Limitações encontradas

- **`tidy-tree`**
  - Única versão publicada, e o [repositório](https://github.com/zxch3n/tidy) não recebe commits desde 2023-05-19.
  - Guarda filhos em caixas separadas na memória, com ponteiros crus e `unsafe` ([código](https://docs.rs/crate/tidy-tree/0.1.0/source/src/layout/tidy_layout.rs)).
  - Percorre a árvore por recursão ([código](https://docs.rs/crate/tidy-tree/0.1.0/source/src/layout/tidy_layout.rs)). Os 511 níveis testados passaram **[E]**.
  - Tem `partial_layout`, que recalcula só o que mudou, mas o código o troca pelo cálculo completo no modo de colunas. No modo livre, mudar um nó custou 0,04 ms na árvore aleatória, 1,4 ms em registros e 3,4 ms no array plano **[E]**: com um pai de dezenas de milhares de filhos, ainda é preciso revisitar todos.
  - No modo de colunas ficou 42% mais alto que a implementação própria na árvore aleatória **[E]**.
  - Não calcula conexões.
- **`graphlay`**
  - Alturas iguais ou quase iguais às da implementação própria e nenhuma sobreposição **[E]**. O algoritmo é linear e sem recursão, segundo a [documentação no código](https://docs.rs/crate/graphlay/0.5.0/source/src/tree.rs).
  - No modo árvore, "port hints and groups are ignored" ([código](https://docs.rs/crate/graphlay/0.5.0/source/src/tree.rs)): a conexão sai do **meio** do nó, não da linha do Campo. As rotas teriam de ser refeitas.
  - Só oferece pai centralizado e colunas por profundidade.
  - Projeto novo: primeira versão em 2026-10-15. Traz cerca de 35 mil linhas, quase todas para grafos gerais.
  - O motor de camadas do mesmo crate levou 21 s na árvore aleatória de 50 mil nós **[E]**.
- **`reingold-tilford`**
  - Com nós de tamanhos variados, deixou caixas sobrepostas e gerou altura de 5,8 × 10¹¹ pixels na árvore aleatória **[E]**. Refaz os contornos a cada irmão ([código](https://docs.rs/crate/reingold-tilford/1.0.0/source/src/lib.rs)).
- **`elk-layout`**
  - O Layered é o único testado que documenta as três coisas de que precisamos: [portas e rota ortogonal](https://eclipse.dev/elk/reference/algorithms/org-eclipse-elk-layered.html) e [pontos de junção](https://eclipse.dev/elk/reference/options/org-eclipse-elk-junctionPoints.html) para desenhar tronco compartilhado.
  - Com as opções padrão, trocou a ordem de cerca de 20 mil pares de irmãos em 50 mil nós **[E]**. A opção [*Consider Model Order*](https://eclipse.dev/elk/reference/options/org-eclipse-elk-layered-considerModelOrder-strategy.html) e a ordem forçada corrigiram isso, mas 5 mil nós de registros passaram a levar 25 s **[E]**.
  - O Mr. Tree manteve a ordem **[E]**, mas sua página [não lista suporte a portas](https://eclipse.dev/elk/reference/algorithms/org-eclipse-elk-mrtree.html).
  - A licença EPL-2.0 ou GPL-3.0+ difere das permissivas dos demais e precisa de análise antes do uso.
- **`dugong`**
  - O README avisa que existe para servir ao `merman` e que sua API "is not a separately supported product surface" ([README](https://docs.rs/crate/dugong/0.13.1)).
- **`connector-routing`** (só leitura, não executado)
  - Roteia conexões ortogonais em volta de obstáculos. O [README](https://docs.rs/crate/connector-routing/0.3.1) informa 1,9 s para 192 caixas e 300 conexões; é um volume muito menor que o do nosso limite.

Há muitos outros portes de dagre e ELK no crates.io, vários publicados em 2026. Não foram testados.

### Tamanho de uma implementação própria

O arquivo do experimento tem 77 linhas muito densas: gerador de árvores, faixas, contorno em colunas, contorno livre e os dois alinhamentos. Código de produto, legível e com testes, seria várias vezes maior. Propriedades fáceis de testar: nenhuma caixa sobreposta, ordem dos irmãos igual à do Texto, e pai na posição esperada.

## Traçado das conexões

O ticket descreve o traçado do ToDiagram como ortogonal, com cantos arredondados e tronco compartilhado. O [relatório do ToDiagram](https://github.com/edalcin/openJSONeditor/blob/research/comportamento-todiagram/docs/pesquisa/comportamento-todiagram.md) confirma que a conexão sai da linha do campo e, em arrays, vai direto a cada item. Cantos e tronco não foram conferidos de novo aqui.

### Geometria (dedução)

Entre duas colunas sobra um vão sem nós. Para cada Campo com filhos:

1. um segmento horizontal sai da linha do Campo até o tronco;
2. um tronco vertical vai do mais alto ao mais baixo entre a linha e os filhos;
3. um ramal horizontal sai do tronco até cada filho.

Como o vão não tem nós, não é preciso desviar de obstáculos. Algoritmos gerais, como o de [Wybrow, Marriott e Stuckey](https://link.springer.com/chapter/10.1007/978-3-642-11805-0_22), resolvem um problema maior: rotas livres entre objetos em qualquer posição.

- **Cantos:** arco no primeiro e no último ramal e na saída. O raio precisa ser limitado à metade do menor segmento vizinho; com filho quase na altura da linha, o arco some ou deforma.
- **Tronco único:** desenhar o tronco uma vez por Campo, e não uma linha completa por filho. Linhas repetidas com transparência escurecem no trecho comum, e um array de 50 mil itens repetiria 50 mil vezes um tronco de milhões de pixels.

### Vários Campos com filhos no mesmo vão [E]

Se todos os troncos ficarem no mesmo x, eles se sobrepõem e não se sabe qual linha vai para onde. Com 50 mil nós, isso ocorreu em 10 mil pares nos registros e 8,6 mil na árvore aleatória.

Uma regra simples de ordenação evitou o problema. Entre dois troncos do mesmo vão, com a linha *i* acima da linha *j*:

- se *j* está na altura dos filhos de *i* ou acima deles, o tronco de *i* fica mais à direita;
- se *i* está na altura dos filhos de *j* ou abaixo deles, o tronco de *j* fica mais à direita.

Resultado: **nenhum cruzamento e nenhuma sobreposição** nos casos testados, em 1,2 ms para 18 mil troncos. Dar a cada Campo uma posição fixa pela ordem no nó gerou de 7 mil a 16 mil cruzamentos na mesma árvore aleatória. A regra depende de colunas alinhadas e da ordem do Texto; foi testada, não provada formalmente.

O custo é largura. Posições distintas necessárias no vão:

| Situação | Pai centralizado | Pai no topo |
|---|---:|---:|
| Registros, 50 mil nós | 2 | 1 |
| Aleatória, 50 mil nós | 6 | 7 |
| Um objeto com 20 campos-objeto | 10 | 19 |
| Um objeto com 100 campos-objeto | 50 | 99 |

Com 8 px entre troncos, 100 campos-objeto pedem um vão de 400 a 800 px. É preciso alargar o vão, apertar o espaçamento ou aceitar sobreposição.

## Recalcular sem saltos

### O que se sabe

- A estabilidade entre versões de um desenho é estudada como "mapa mental" ([Misue et al., 1995](https://doi.org/10.1006/jvlc.1995.1010)).
- A evidência é mista. [Um experimento](https://link.springer.com/chapter/10.1007/978-3-642-36763-2_42) achou que preservá-lo acelera e reduz erros ao localizar pontos e rotas. [Outro](https://pubmed.ncbi.nlm.nih.gov/20498503/) achou pouca influência em erro e tempo. Nenhum trata de um editor de JSON.
- Há algoritmos que atualizam a árvore após inserir e apagar, como o de [Moen, 1990](https://doi.org/10.1109/52.56447), descrito por [van der Ploeg](https://ir.cwi.nl/pub/21856/21856B.pdf). Eles economizam tempo; não garantem, por si, que os nós fiquem parados.

### Recolher um Campo, medido [E]

Sessenta recolhimentos ao acaso em árvores de 50 mil nós. "Vizinhos" são os nós a até 600 px na vertical e 1.000 px na horizontal do nó clicado. A coluna de vizinhos supõe que a câmera se move junto, mantendo o nó clicado parado na tela.

| Árvore e método | Deslocamento do nó clicado: mediana / máximo | Vizinhos que ainda mudam: mediana | Maior mudança entre vizinhos: mediana / máximo |
|---|---:|---:|---:|
| Registros, contorno, pai no centro | 102 / 102 px | 13 de 13 | 102 / 102 px |
| Registros, contorno, pai no topo | 0 / 0 px | 4 de 13 | 156 / 156 px |
| Registros, faixas, pai no centro | 78 / 78 px | 13 de 13 | 102 / 102 px |
| Registros, faixas, pai no topo | 0 / 0 px | 4 de 13 | 156 / 156 px |
| Aleatória, contorno, pai no centro | 46 / 20.419 px | 8 de 14 | 106 / 20.819 px |
| Aleatória, contorno, pai no topo | 0 / 45.784 px | 1 de 14 | 48 / 45.784 px |
| Aleatória, faixas, pai no centro | 60 / 7.608 px | 6 de 8 | 58 / 700 px |
| Aleatória, faixas, pai no topo | 0 / 0 px | 0 de 9 | 0 / 332 px |

- **Pai no centro:** tudo em volta se mexe, para cima e para baixo do ponto clicado.
- **Faixas com pai no topo:** o que está acima não se move; só desce ou sobe o que vem depois, como em um editor de texto.
- **Contorno:** uma mudança local pode deslocar nós em dezenas de milhares de pixels, porque o algoritmo redistribui o espaço entre irmãos. É raro, mas é o pior salto.
- O preço das faixas é a altura: quase o dobro na árvore aleatória, nada nos registros.

### Técnicas disponíveis (dedução)

| Técnica | Efeito | Limite |
|---|---|---|
| Ancorar a câmera no nó clicado, ou no nó sob o cursor do Texto | O ponto de atenção fica parado | Os vizinhos ainda se movem; se o nó sumir, é preciso outra âncora, como o pai |
| Animar da posição antiga para a nova | Mostra para onde cada nó foi | Só para os nós visíveis antes ou depois; saltos muito longos não são legíveis |
| Reaproveitar a identidade dos nós entre versões | Permite ancorar, animar e manter o que está recolhido | A chave não basta: há duplicadas, e inserir em um array muda os índices |
| Adiar o recálculo durante a digitação | Evita tremor a cada tecla | O Diagrama fica atrasado em relação ao Texto |
| Arredondar larguras de coluna para cima | Evita mover colunas a cada letra digitada | Desperdiça largura |

Com colunas alinhadas, alargar um único nó pode deslocar para o lado todas as colunas à direita, em todo o documento. No layout livre, só se deslocam os descendentes daquele nó, mas a altura dos vizinhos também pode mudar.

## Milhares de nós

### Desenhar só o que aparece [E]

Com colunas, os nós de cada uma ficam ordenados por y, e a área visível sai por busca binária. Área de 1920 × 1080, 50 mil nós:

| Forma | Montar o índice | Consulta | Nós visíveis: zoom 100% | 10% | 1% |
|---|---:|---:|---:|---:|---:|
| Registros | menos de 1 ms | menos de 1 µs | 16 | 158 | 1.571 |
| Plano | menos de 1 ms | menos de 1 µs | 8 | 71 | 710 |
| Aleatória | menos de 1 ms | até 2 µs | 5 | 184 | 1.818 |
| Profunda | menos de 1 ms | até 16 µs | 37 | 2.979 | 43.091 |

- Os números são médias em posições ao acaso e contam só os nós, não as conexões.
- Encontrar os nós é desprezível. O custo está em desenhar milhares deles com pouco zoom; nesse caso o texto já é ilegível e um desenho simplificado bastaria.
- **Conexões precisam de teste próprio.** O tronco de um array pode cruzar a tela sem que o nó pai nem nenhum dos filhos extremos apareçam. Deve-se testar o intervalo vertical do tronco, não os nós das pontas, e cortar o tronco na borda da tela.

### Precisão

Números de 32 bits, comuns em placas de vídeo ([regras do Direct3D 11](https://learn.microsoft.com/en-us/windows/win32/direct3d11/floating-point-rules)), perdem precisão nestas alturas **[E]**:

| Coordenada | Menor passo representável em `f32` |
|---:|---:|
| 3.439.640 (registros, 50 mil) | 0,25 px |
| 7.608.436 (plano, 50 mil) | 0,5 px |
| 30.432.124 (plano, 200 mil) | 2 px |

Isso faz texto e linhas tremerem ao mover o canvas. A saída usual é guardar posições em `f64` e subtrair a origem da câmera antes de converter para `f32`.

### Arrays muito longos

- Um array raiz com 50 mil itens vira uma coluna de milhões de pixels. Nenhum algoritmo das famílias A a D muda isso, pois todos empilham os itens em uma coluna.
- Enquadrar 3,4 milhões de pixels em uma tela de 1080 exige zoom de 0,03%: cada nó fica com menos de um décimo de pixel.
- Com o pai no centro, o nó raiz fica a milhões de pixels do primeiro item. Com o pai no topo, fica ao lado dele.
- Alternativas fora do algoritmo: mostrar itens em lotes, recolher arrays longos ao abrir, ou quebrar em várias colunas. São decisões de produto.

## Riscos

| Risco | Fato | Consequência |
|---|---|---|
| Medir texto domina o tempo | O layout precisa de largura e altura de cada nó antes de começar; não foi medido | Testar com 50 mil nós no protótipo; guardar medidas por texto e fonte |
| Fonte ou escala muda | Altera todos os tamanhos | Recalcular tudo, com medição completa |
| Defeito do artigo de van der Ploeg | Corrigido só no código dos autores | Partir da versão corrigida |
| Recursão | JSON pode ter 512 níveis; `rust-sugiyama` estourou a pilha em outra situação **[E]** | Percorrer sem recursão |
| Pai mais alto que os filhos | Objeto com muitos campos e um filho pequeno | O algoritmo precisa reservar a altura do pai; testar nas duas regras de alinhamento |
| Muitos campos-objeto | Exige um tronco por Campo | Definir largura máxima do vão |
| Resultado atrasado | O cálculo roda em segundo plano enquanto o Texto muda | Numerar versões e descartar layout antigo |
| Abandono de dependência | `tidy-tree` parado desde 2023; `graphlay` tem dois meses | Pesar contra manter poucas centenas de linhas próprias |

## O que não foi confirmado

- Tempo para medir texto e para desenhar, que dependem da biblioteca de interface.
- Se 60 quadros por segundo são viáveis com milhares de nós visíveis.
- Memória usada por cada opção e acréscimo ao tamanho do binário.
- Comportamento com arquivos JSON reais; todas as árvores foram geradas.
- Desempenho em máquina modesta. A usada é topo de linha.
- Como o ToDiagram calcula posições, ordena troncos ou trata muitos campos-objeto.
- A regra de ordenação dos troncos fora dos casos testados, e no layout livre.
- Percepção de usuários: os deslocamentos foram medidos em pixels, não em conforto.

## Perguntas abertas

Para o ticket [#14](https://github.com/edalcin/openJSONeditor/issues/14):

1. O pai fica no centro dos filhos ou alinhado ao topo? É o que mais afeta os saltos.
2. Vale perder altura, com faixas, para ganhar estabilidade?
3. Colunas alinhadas por profundidade ou distância fixa entre pai e filho?
4. Qual nó serve de âncora quando a mudança vem do Texto, e não de um clique?
5. Arrays longos aparecem inteiros, em lotes ou recolhidos?
6. Há largura máxima para os nós? Ela limita a largura das colunas e a quebra do texto.
7. Com muitos campos-objeto, o vão cresce ou os troncos podem se sobrepor?
8. A animação existe? Com que duração, e a partir de qual distância é substituída por um corte?

## Experimentos

Executados em 2026-12-20 em um desktop com AMD Ryzen 9 9950X3D, 64 GB e Windows 11, com Rust 1.96.0 em modo `release` e LTO. O código é descartável e ficou fora do repositório. Outros processos rodavam na mesma máquina: entre uma execução e outra, os tempos variaram até cerca de 50%. Servem para ordem de grandeza.

- **Árvores:** quatro formas geradas com semente fixa. Nós de 120 a 360 px de largura, 28 px de cabeçalho e 24 px por linha; 80 px entre colunas e 16 px entre irmãos. Em registros, 10 mil e 50 mil são 9.996 e 49.996 nós.
- **Layout próprio:** escrito a partir dos artigos, com a correção publicada pelos autores e sem recursão, em uma única thread.
- **Crates:** mesmas árvores, um processo por execução, limite de 20 a 30 segundos. Mediana de 5 execuções para `tidy-tree`, `graphlay` e `reingold-tilford`, de 5 ou 3 para `dugong` e de 3 para o Mr. Tree; execução única para os demais.
- **Conferência:** sobreposição de caixas e ordem dos irmãos em todos os resultados próprios e nos de `tidy-tree`, `graphlay`, `reingold-tilford` e ELK. As posições de `dugong`, `rust-sugiyama` e `layout-rs` não foram conferidas.
- **Conexões:** contagem de cruzamentos e sobreposições entre troncos do mesmo vão, com 10 mil e 50 mil nós, em colunas.
- **Recolher:** 60 nós sorteados por método, retirando os descendentes do último Campo com filhos e recalculando tudo.
- **Área visível:** 2.000 posições de câmera por caso.
