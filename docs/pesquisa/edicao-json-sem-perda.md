---
type: Research
title: Edição de JSON que preserva a formatação
description: Técnicas e crates em Rust para alterar um ponto do JSON reescrevendo só o trecho afetado, com comparação, medições, riscos e perguntas abertas.
---

# Edição de JSON que preserva a formatação

Pesquisa do ticket [#4](https://github.com/edalcin/openJSONeditor/issues/4), feita em 2026-12-20. Reúne fatos e riscos; não escolhe uma solução.

## Resumo

- A técnica é conhecida: manter o **Texto** como fonte da verdade, analisar com a posição de cada chave e valor e transformar cada ação do **Diagrama** em uma substituição de intervalo. O `jsonc-parser` da Microsoft faz isso: calcula edições `{offset, length, content}` ([README](https://github.com/microsoft/node-jsonc-parser#api)).
- Nenhum crate examinado reúne as quatro coisas de que o editor precisa: posições, recuperação de erros, JSON estrito e edições prontas em forma de intervalo.
- `jsonc-parser` (dprint) tem a melhor API de edição, mas para no primeiro erro, sua árvore editável não expõe posições e ele reformata objetos de uma linha ao inserir.
- `tree-sitter-json` e `biome_json_parser` se recuperam de erros. O primeiro rejeita `1e+5` na versão publicada; o segundo não compila no Rust 1.96 e traz 98 crates.
- Reanalisar tudo é barato: de 1 a 8 ms por MB nos analisadores com posições mais rápidos. A análise incremental só se paga em documentos grandes ou com analisadores lentos.
- Um analisador próprio pequeno é viável. Um experimento descartável, sem dependências, cobriu posições, recuperação e edição de JSON estrito.

## Método

Fontes: API do crates.io, código publicado dos crates, repositórios oficiais e especificações. Afirmações marcadas com **[E]** vêm de experimentos descartáveis, descritos em [Experimentos](#experimentos).

## Quatro famílias de técnica

| Técnica | Como funciona | Efeito no Texto |
|---|---|---|
| A. Valor e reescrita total | Lê para um valor em memória e grava tudo de novo | Perde espaços, escapes e chaves duplicadas |
| B. Posições e substituição de intervalo | Lê para uma árvore com intervalos de bytes; cada ação vira uma ou mais substituições no Texto | Só muda o intervalo; vírgulas e indentação ficam por nossa conta |
| C. Árvore sem perda e mutável (CST) | A árvore guarda espaços, vírgulas e comentários; altera-se a árvore e imprime-se tudo | Preserva o que não foi tocado, mas é preciso descobrir o que mudou para avisar o editor de texto |
| D. Árvore sem perda imutável e incremental | A árvore serve para ler e localizar; a edição é feita no Texto, como em B | Igual a B |

## Comparação dos crates

Versões e datas: API do crates.io (`https://crates.io/api/v1/crates/<nome>`), consultada em 2026-12-20. "Dep." é a contagem de crates em uso normal, incluindo o próprio **[E]**.

| Crate | Versão (data) | Posições | JSON incompleto | Duplicadas | Número original | Comentários / vírgula final | Incremental | Dep. |
|---|---|---|---|---|---|---|---|---|
| [`jsonc-parser`](https://crates.io/crates/jsonc-parser), AST | 0.34.2 (2026-12-04) | Sim | Não: devolve só o primeiro erro | Mantém | Mantém | Sim / sim, configurável | Não | 1 |
| `jsonc-parser`, CST | idem | **Não na API pública** | Não | Mantém | Mantém | Sim / sim | Não | 1 |
| [`tree-sitter`](https://crates.io/crates/tree-sitter) + [`tree-sitter-json`](https://crates.io/crates/tree-sitter-json) | 0.27.3 (2026-12-14) + 0.24.8 (2024-11-11) | Sim | Sim, com nós `ERROR` e `MISSING` | Mantém | Mantém | Sim / não | **Sim** | 9, mais código C |
| [`biome_json_parser`](https://crates.io/crates/biome_json_parser) | 0.7.3 (2026-11-18) | Sim | Sim, com nós `BOGUS` | Mantém | Mantém | Sim / sim, configurável | Não encontrado na API do crate | 98 |
| [`json-syntax`](https://crates.io/crates/json-syntax) | 0.13.1 (2026-10-19) | Sim, em `JsonCodeMap` | Não | Mantém | Mantém | Não / não | Não | 28 |
| [`json-five`](https://crates.io/crates/json-five), módulo `rt` | 0.3.1 (2026-01-08) | Não encontradas na árvore `rt` | Não | Mantém | Mantém | JSON5 | Não | 2 |
| [`json-spanned-value`](https://crates.io/crates/json-spanned-value) | 0.2.2 (2020-10-10) | Sim | Não | Rejeita por padrão | Perde | Não / não | Não | 11 |
| [`serde_json`](https://crates.io/crates/serde_json) | 1.0.157 (2026-12-07) | Não | Não | Fica a última | Só com `arbitrary_precision` | Não / não | Não | 9 |
| [`rowan`](https://crates.io/crates/rowan) | 0.17.0 (2026-08-02); 0.18 em alfa | Sim | Depende do analisador que escrevermos | Idem | Idem | Idem | Reúso manual de nós | não medido |
| Analisador próprio | — | Sim | Sim, se projetado | Mantém | Mantém | Opcional | Opcional | 0 |

Também vistos e fora da tabela:

- [`nondestructive`](https://docs.rs/crate/nondestructive/0.2.2) faz edição sem perda, mas só de YAML e TOML, e se declara incompleto.
- [`hifijson`](https://docs.rs/crate/hifijson/0.5.1) é um analisador sem dependências que preserva números. Não oferece árvore editável.
- [`cstree`](https://crates.io/crates/cstree) 0.15.0 (2026-12-18) é uma alternativa ao `rowan`; exige Rust 1.95 e também não traz gramática JSON.

## Achados por opção

### `jsonc-parser` (dprint)

- A CST oferece `append`, `insert`, `remove`, `set_value`, `replace_with` e `set_raw_value` ([código](https://docs.rs/crate/jsonc-parser/0.34.2/source/src/cst/mod.rs)).
- **Renomear:** não há método dedicado; funciona trocando o texto bruto da chave com `set_raw_value` **[E]**.
- **Mover:** não há método dedicado. A ordenação (`sort_properties`, `sort_elements`), [incluída em setembro de 2026](https://github.com/dprint/jsonc-parser/commit/d5f3f22a), reposiciona um campo no mesmo objeto se receber uma função de comparação adequada **[E]**.
- **Estilo:** detecta indentação e fim de linha do documento. Tabulação e CRLF foram respeitados **[E]**. O fim de linha adotado é o primeiro encontrado na busca pela árvore ([código](https://docs.rs/crate/jsonc-parser/0.34.2/source/src/cst/mod.rs)).
- **Reformatação:** inserir um campo em `{"a":1,"b":2}` espalha o objeto inteiro em várias linhas **[E]**. O código força várias linhas ao inserir propriedade.
- **Comentários:** ao apagar um campo, remove o comentário na mesma linha e mantém o da linha de cima **[E]**.
- **Posições:** os nós da CST não expõem intervalo. Para sincronizar a seleção seria preciso usar também a AST ou somar comprimentos.
- **Threads:** a CST usa `Rc<RefCell<…>>`, portanto não pode ser enviada a outra thread.
- **Erros:** as funções devolvem `Result` com um único erro ([código](https://docs.rs/crate/jsonc-parser/0.34.2/source/src/parse_to_ast.rs)). Durante a digitação não há árvore parcial. A exceção é vírgula ausente, aceita por padrão.
- **Não é estrito mesmo com todas as opções desligadas [E]:** aceita tabulação crua dentro de texto, espaço inseparável (U+00A0) e documento vazio.
- **Recusa entradas válidas [E]:** `"\ud800"` solto, permitido pela gramática, e arquivo com BOM. A correção do BOM está em um [PR aberto](https://github.com/dprint/jsonc-parser/pull/94).
- **Profundidade:** limite fixo de 512 níveis ([código](https://docs.rs/crate/jsonc-parser/0.34.2/source/src/parse_to_ast.rs)).

### `tree-sitter` + `tree-sitter-json`

- Após cada edição, informa-se o intervalo alterado e a nova análise reaproveita a árvore antiga ([documentação](https://tree-sitter.github.io/tree-sitter/using-parsers/3-advanced-parsing.html)).
- A árvore pode ir para outra thread: `Tree` e `Parser` implementam `Send` e `Sync` ([código](https://docs.rs/crate/tree-sitter/0.27.3/source/binding_rust/lib.rs)).
- **Defeito na versão publicada:** `1e+5` é marcado como erro **[E]**. A [gramática 0.24.8](https://docs.rs/crate/tree-sitter-json/0.24.8/source/grammar.js) só aceita sinal negativo no expoente. A [correção](https://github.com/tree-sitter/tree-sitter-json/commit/f1e41601eccfb5864e6eb90d23a2f21087f67d9f) é de agosto de 2026 e não saiu no crates.io.
- **Não valida JSON [E]:** aceita `1.`, duas raízes, `"\uZZ"`, documento vazio e caracteres de controle em textos. Seria necessário um validador à parte.
- A gramática aceita comentários, mas não vírgula final **[E]**.
- Só lê: as edições e as mensagens de erro ficam por nossa conta.
- Compila código C (`cc` em `build-dependencies`), o que exige compilador C na máquina de build ([manifesto](https://docs.rs/crate/tree-sitter/0.27.3/source/Cargo.toml)).

### `biome_json_parser` e `rowan`

- O crate se descreve como "extremely fast, lossless, and error tolerant" ([código](https://docs.rs/crate/biome_json_parser/0.7.3/source/src/lib.rs)).
- Reproduziu o texto original em todos os 28 casos, inclusive nos inválidos, e acertou a validação estrita nos casos testados **[E]**.
- **Não compila no Rust 1.96 [E]:** `biome_diagnostics` 0.7.3 usa um recurso ainda instável nessa versão (erro E0658). O crate não declara versão mínima. Compilou com o Rust 1.100.1, a [versão fixada pelo projeto](https://github.com/biomejs/biome/blob/main/rust-toolchain.toml).
- Antes da 0.7.3, a última versão no crates.io era a 0.5.7, de março de 2024 ([versões](https://crates.io/crates/biome_json_parser/versions)).
- Limita a árvore a 3072 níveis ([código](https://docs.rs/crate/biome_parser/0.7.3/source/src/tree_sink.rs)).
- `rowan` é só a estrutura da árvore; léxico, gramática e edição teriam de ser escritos ([README](https://docs.rs/crate/rowan/0.18.0-alpha.2)).

### `json-syntax`

- Segue a RFC 8259, guarda números na forma escrita e mantém duplicadas na ordem ([README](https://docs.rs/crate/json-syntax/0.13.1)). Rejeitou todas as entradas inválidas testadas, mas também recusa `"\ud800"` solto **[E]**; a [opção](https://docs.rs/crate/json-syntax/0.13.1/source/src/parse/mod.rs) para aceitá-lo troca o caractere por U+FFFD.
- `JsonCodeMap` dá o intervalo de cada fragmento, inclusive de chaves ([código](https://docs.rs/crate/json-syntax/0.13.1/source/src/code_map.rs)).
- Não devolve árvore parcial. Exige Rust 1.96.
- O README promete "No stack overflow", mas 100.000 arrays aninhados derrubaram o processo **[E]**. Não foi apurado se a falha está na leitura ou na liberação da memória.

### `json-five`

- **Corrompe o Texto em um caso simples [E]:** ler e reimprimir `[1 /*c*/, 2]` pelo módulo `rt` devolve `[1 /*c*, 2]`, que é inválido. O teste foi feito na 0.3.1.
- 2.000 arrays aninhados já estouraram a pilha **[E]**.

### `serde_json`

- `preserve_order` mantém a ordem das chaves; `arbitrary_precision` mantém o número como escrito ([manifesto](https://docs.rs/crate/serde_json/1.0.157/source/Cargo.toml.orig)).
- `RawValue` preserva o trecho original de um valor ([código](https://docs.rs/crate/serde_json/1.0.157/source/src/raw.rs)), mas não os espaços em volta nem os escapes das chaves.
- Sem `arbitrary_precision`, o experimento perdeu dados em um passo **[E]**: `{"k":1,"k":2,"n":1.10,"z":12345678901234567890123,"s":"\u00e9\/"}` virou `{"k":2,"n":1.1,"z":1.2345678901234568e+22,"s":"é/"}`.
- Limite padrão de 128 níveis ([código](https://docs.rs/crate/serde_json/1.0.157/source/src/de.rs)).
- Serve para validar ou converter; não serve como modelo do **Documento**.

### Referência: `node-jsonc-parser` (Microsoft)

Versão 3.3.1, de 2024-06-24; há uma 4.0.0-next.2, de 2026-06-16 ([npm](https://registry.npmjs.org/jsonc-parser)). Regras de vírgula em [`edit.ts`](https://github.com/microsoft/node-jsonc-parser/blob/main/src/impl/edit.ts):

- **Inserir:** depois do irmão anterior, com vírgula antes; no início, com vírgula depois; em recipiente vazio, sem vírgula.
- **Apagar:** o primeiro leva junto tudo até o próximo irmão; os demais levam tudo desde o fim do anterior.

Três efeitos a evitar, observados na 3.3.1 **[E]**:

- Com formatação ligada, inserir um campo reformatou o campo vizinho `[1,2,  3]` em várias linhas.
- Apagar o primeiro campo removeu também o comentário que descrevia o segundo.
- Com chaves duplicadas, a edição por caminho atinge só a primeira. O caminho não identifica um **Campo** de forma única; o intervalo ou o índice, sim.

Por outro lado, mostra que a recuperação cabe em um analisador pequeno: de `{"a": 1, "b": , "c": {…}}` saem os três campos **[E]**.

### Analisador próprio

O experimento usou descida recursiva, lista plana de nós com intervalos e recuperação por vírgula, fechamento e fim de linha. O arquivo tem 47 linhas, muito densas; código de produto seria várias vezes maior. Faltam nele decodificação de escapes, detecção de duplicadas, mensagens para o usuário e testes de conformidade.

O custo é de manutenção: gramática, recuperação e testes ficam por nossa conta. Um conjunto público para conformidade é o [JSONTestSuite](https://github.com/nst/JSONTestSuite); não foi executado aqui.

## Como aplicar cada ação como edição de texto

Regras derivadas da referência da Microsoft e ajustadas para não reformatar vizinhos. "Elemento" é o campo inteiro (chave, dois-pontos e valor) ou o item do array.

| Ação | Edição no Texto |
|---|---|
| Alterar valor | Substituir o intervalo do valor |
| Renomear | Substituir o intervalo da chave, com as aspas e os escapes refeitos |
| Trocar tipo | Substituir o intervalo do valor; objeto ou array novo precisa de indentação |
| Inserir antes de `i` | Em `início(i)`, inserir `elemento` + `,` + separador copiado de um irmão |
| Inserir no fim | Em `fim(último)`, inserir `,` + separador + `elemento` |
| Inserir em recipiente vazio | Substituir o miolo; a indentação vem do nível acima |
| Apagar, havendo próximo | Remover de `início(i)` a `início(i+1)` |
| Apagar o último | Remover de `fim(i-1)` a `fim(i)` |
| Apagar o único | Esvaziar o miolo |
| Mover no mesmo recipiente | Trocar os elementos e manter separadores no lugar, em uma só substituição |
| Mover para outro recipiente | Apagar e inserir na mesma transação, aplicando do maior deslocamento para o menor |

**[E]** As regras de inserir, apagar e mover no mesmo recipiente foram testadas em 61.745 edições aleatórias de JSON estrito, com CRLF, LF e tabulação misturados, escapes e chaves duplicadas. Todas geraram JSON válido, com os elementos esperados. O teste não cobriu comentários, a indentação de valores de várias linhas, recipiente vazio com várias linhas nem mudança de recipiente.

## Desempenho

### Medições publicadas

- [`jsonc-parser`](https://dprint.github.io/jsonc-parser/dev/bench/): 40,6 ms para a AST do caso `citm_catalog_json_large`, no commit de 2026-12-08. O [código do teste](https://github.com/dprint/jsonc-parser/blob/main/benches/bench.rs) repete seis vezes um arquivo de 500 kB, o que dá cerca de 74 MB/s (cálculo nosso).
- [`serde_json`](https://github.com/serde-rs/json-benchmark): de 300 a 420 MB/s para o valor em memória. São números antigos: versão 1.0.72, em um processador de 2015.
- Não foram encontradas medições publicadas e atuais de `tree-sitter-json` ou do analisador JSON do Biome.

### Medições próprias [E]

Mediana de 15 execuções, em milissegundos, sem contar a liberação da memória. Um único formato de dados: array de objetos pequenos, indentado com dois espaços. Servem para ordem de grandeza.

| Operação | 100 kB | 1 MB | 10 MB | 51 MB |
|---|---:|---:|---:|---:|
| Analisador próprio, com posições e recuperação | 0,06 | 1,3 | 11 | 59 |
| `jsonc-parser` AST | 0,6 | 5,1 | 53 | 241 |
| `serde_json` `Value` (sem posições) | 0,6 | 5,8 | 47 | 254 |
| `json-syntax` com posições | 0,9 | 8,3 | 75 | 568 |
| `json-spanned-value` | 1,1 | 11 | 95 | 651 |
| `json-five` `rt` | 2,0 | 20 | 192 | 1.110 |
| `biome_json_parser` (Rust 1.100.1) | 2,2 | 16 | 191 | 1.024 |
| `jsonc-parser` CST, ler | 4,4 | 48 | 471 | 3.370 |
| `jsonc-parser` CST, imprimir tudo | 0,4 | 16 | 150 | 747 |
| `tree-sitter` completo | 7,5 | 78 | 746 | 4.027 |
| `tree-sitter` incremental, um caractere | 0,1 | 1,1 | 13 | 149 |
| Inserir e remover um byte no meio de uma `String` | 0,001 | 0,009 | 0,4 | 1,3 |

- O analisador próprio faz menos que os outros: não decodifica textos nem números. A diferença não é só de eficiência.
- Um quadro a 60 Hz dura 16,7 ms. Nesta máquina, reanalisar tudo com posições cabe nesse tempo até cerca de 3 MB com a AST do `jsonc-parser` e 10 MB com o analisador próprio.
- O incremental do `tree-sitter` também cresceu com o tamanho do documento nesse formato.
- Refazer o **Diagrama** (nós, posições e desenho) não foi medido e pode custar mais que a análise.

### Tamanho do binário [E]

Programa mínimo otimizado para tamanho, para Windows x64. Acréscimo sobre um programa vazio de 121 kB:

| Opção | Acréscimo |
|---|---:|
| Analisador próprio | 4 kB |
| `jsonc-parser` AST | 26 kB |
| `json-syntax` | 29 kB |
| `serde_json` | 32 kB |
| `jsonc-parser` CST | 65 kB |
| `tree-sitter` + JSON | 68 kB |
| `biome_json_parser` (outra versão do Rust) | 245 kB |

Nenhuma opção pesa no tamanho final. O que as separa é o número de dependências e o tempo de compilação.

## Onde guardar o Texto

- `String`: simples, contígua e suficiente para os analisadores acima, que recebem `&str`. Inserir no meio custou cerca de 1 ms em 51 MB **[E]**.
- [`ropey`](https://docs.rs/crate/ropey/2.0.0-beta.1): estrutura em árvore para textos grandes; declara edições em poucos microssegundos mesmo com gigabytes. A versão estável é a 1.6.1, de 2023-10-18; a 2.0 está em beta desde 2025-08-02 ([versões](https://crates.io/crates/ropey/versions)).
- [`crop`](https://crates.io/crates/crop) 0.4.3 (2025-04-25): alternativa com `insert`, `delete` e `replace` por deslocamento em bytes ([código](https://docs.rs/crate/crop/0.4.3/source/src/rope/rope.rs)).
- Com texto em blocos, quase todo analisador exigiria uma cópia contígua a cada análise. O `tree-sitter` é exceção: lê por função ([`parse_with_options`](https://docs.rs/tree-sitter/0.27.3/tree_sitter/struct.Parser.html)).
- A biblioteca de interface pode impor o próprio buffer e a própria unidade de posição (bytes, caracteres ou UTF-16). Isso depende de outro ticket.

## Riscos e casos de borda

| Caso | Fato | Consequência |
|---|---|---|
| Vírgulas | JSON não aceita vírgula final; JSON5 aceita ([spec](https://spec.json5.org/)); em JSONC o suporte é opcional ([spec](https://jsonc.org/)) | Apagar o último elemento precisa levar a vírgula anterior |
| Comentários | Podem estar entre o valor e a vírgula ou acima do campo | Se aceitos, é preciso definir a quem cada comentário pertence ao apagar e mover |
| Indentação | Não há padrão; o documento pode misturar estilos | Copiar do irmão mais próximo; definir um padrão para documento vazio ou em uma linha |
| Objeto movido de nível | As linhas internas têm a indentação antiga | Decidir entre reindentar (edição maior) e preservar os bytes |
| CRLF | Um documento pode misturar LF e CRLF | Copiar o separador do irmão; não normalizar sem pedido. Verificar se o componente de texto normaliza sozinho |
| Chaves duplicadas | A RFC diz que os nomes devem ser únicos (SHOULD), mas não proíbe; o comportamento é imprevisível ([seção 4](https://www.rfc-editor.org/rfc/rfc8259#section-4)) | Identificar campo por posição, não por chave; `"a"` e `"\u0061"` são a mesma chave |
| Escapes | `"\u00e9"` e `"é"` têm o mesmo valor | Só reescrever o texto que o usuário editou; comparar antes de gravar |
| Substituto UTF-16 solto | `"\uDEAD"` é permitido pela gramática ([seção 8.2](https://www.rfc-editor.org/rfc/rfc8259#section-8.2)), mas não cabe em `String` do Rust | Manter o trecho bruto; definir como exibir no Diagrama |
| Números | `1E400` e inteiros acima de 2^53 são válidos, com risco de interoperabilidade ([seção 6](https://www.rfc-editor.org/rfc/rfc8259#section-6)) | Guardar e editar como texto; nunca passar por `f64` |
| BOM | Quem lê PODE ignorar ([seção 8.1](https://www.rfc-editor.org/rfc/rfc8259#section-8.1)) | Retirar antes da análise, corrigir deslocamentos e devolver ao salvar |
| Profundidade | Limites vão de 128 níveis a nenhum; alguns crates derrubam o processo **[E]** | Definir limite e mensagem própria |
| Texto inválido | Com recuperação, a árvore é um palpite: em `{"a": [1, 2, "c": 3}` cada analisador entendeu algo diferente **[E]** | Editar pelo Diagrama sobre árvore parcial pode alterar o lugar errado |
| Posições antigas | Todo intervalo vale só para uma versão do Texto | Numerar versões e recusar edição calculada sobre versão anterior |
| Seleção e Recolher | Os intervalos mudam a cada edição | Reencontrar o nó por caminho de índices ou deslocar os intervalos |
| Desfazer | Uma ação pode gerar mais de uma substituição | Agrupar em uma única entrada do histórico |

## O que não foi confirmado

- Memória usada por cada opção.
- Desempenho com outros formatos: textos longos, uma só linha, muito aninhamento ou máquina modesta.
- Conformidade completa com o JSONTestSuite.
- Integração com o componente de texto, que depende da biblioteca de interface.
- Se o `tree-sitter-json` terá nova versão no crates.io.

## Perguntas abertas

1. A v1 aceita só JSON estrito, ou também abre comentários e vírgulas finais (JSONC)? É o que mais muda a comparação.
2. Com o Texto inválido, o Diagrama congela na última versão válida, mostra a árvore parcial só para leitura ou permite editar?
3. Ao inserir em um objeto de uma linha, mantém-se uma linha ou quebra-se?
4. Ao mover um objeto entre níveis, reindenta-se o conteúdo ou preservam-se os bytes?
5. Chaves duplicadas: exibir todas com aviso, ou bloquear a edição pelo Diagrama?
6. Qual tamanho de documento a v1 garante? Isso decide se a análise completa basta.
7. Aceita-se manter um analisador próprio, com testes de conformidade, em troca de zero dependências?

## Experimentos

Executados em 2026-12-20, em um desktop x64 com Windows 11, Rust 1.96.0 em modo `release`, com código descartável mantido fora do repositório. O Biome foi compilado à parte com o Rust 1.100.1. As versões são as da tabela de comparação.

- **Aceitação:** 28 entradas curtas, válidas e inválidas, em cada analisador, comparando aceitação e texto reimpresso.
- **Recuperação:** cinco documentos quebrados, com impressão da árvore obtida.
- **Edição na CST:** inserir, apagar, renomear, mover e trocar tipo em documentos com CRLF, tabulação, uma linha e comentários.
- **Referência:** `jsonc-parser` 3.3.1 do npm no Node.js 22, com e sem formatação.
- **Regras de edição:** 61.745 edições aleatórias, conferidas com o `json-syntax`.
- **Tempo e tamanho:** arquivos gerados de 100 kB a 51 MB; binários com `opt-level = "z"`, LTO e `strip`.
- **Profundidade:** arrays aninhados com 200, 600, 2.000 e 100.000 níveis.
