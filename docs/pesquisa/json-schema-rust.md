---
type: Research
title: JSON Schema em Rust
description: O que o ecossistema Rust oferece para validar enquanto se digita, gerar schema, gerar dados de exemplo e resolver $ref sem acesso à rede.
---

# JSON Schema em Rust

Pesquisa do ticket [#6](https://github.com/edalcin/openJSONeditor/issues/6). Versões, datas e relatórios consultados em **20/12/2026**. Este documento reúne fatos e riscos; não escolhe.

Cada afirmação traz a fonte. As marcadas com **[experimento]** vêm de programas descartáveis, descritos em [Como os experimentos foram feitos](#como-os-experimentos-foram-feitos).

## Resumo

- **Validar:** há três crates viáveis: `jsonschema`, `boon` e `corvus-json-schema`. As três cobrem os drafts 4, 6, 7, 2019-09 e 2020-12 e informam o local do erro como JSON Pointer.
- **Rede:** só `jsonschema` traz cliente HTTP, e ele vem **ligado por padrão**. Com `default-features = false`, sai do binário.
- **Arquivos locais:** `boon` lê `$ref` com `file://` por padrão. É preciso trocar o carregador.
- **Resolver `$ref`:** `jsonschema` já tem `dereference()`, que mantém ciclos como `$ref`. O resultado pode crescer exponencialmente.
- **Gerar schema:** há opções prontas, todas com ressalvas. Nenhuma combina saída em JSON Schema, poucas dependências e fusão de itens de array.
- **Gerar dados de exemplo:** não foi encontrada crate madura. A única alternativa nativa testada produziu dados inválidos em vários casos comuns.
- **Posição no Texto:** nenhum validador informa linha ou coluna. É preciso um parser que guarde posições, para converter JSON Pointer em trecho.

## Comportamento de referência: ToDiagram

Segundo a [documentação do ToDiagram](https://todiagram.com/docs/editor/json-schema):

- O documento é verificado contra o schema anexado enquanto se digita.
- Se não confere, o botão **JSON Schema** fica amarelo com um aviso, e passar o mouse mostra o problema. **Disable** desliga a validação.
- O diálogo tem três ferramentas: gerar schema a partir dos dados, gerar dados de exemplo **em uma nova aba** e substituir cada `$ref` pela definição.

A página não informa drafts aceitos, tratamento de `$ref` remoto ou recursivo, nem marcação do erro no texto ou no diagrama.

## Validação

### Comparação

| | `jsonschema` | `boon` | `corvus-json-schema` |
|---|---|---|---|
| Versão e data | [0.66.1, 14/12/2026](https://crates.io/crates/jsonschema/0.66.1) | [0.6.1, 07/01/2025](https://crates.io/crates/boon/0.6.1) | [0.2.2, 06/11/2026](https://crates.io/crates/corvus-json-schema/0.2.2) |
| Licença | MIT | MIT OR Apache-2.0 | Apache-2.0 |
| Rust mínimo | 1.85 | não declarado | [1.89](https://docs.rs/crate/corvus-json-schema/0.2.2/source/Cargo.toml) |
| Downloads em 90 dias | 62,2 milhões | 1,05 milhão | 1.055 |
| Drafts | 4, 6, 7, 2019-09, 2020-12 | os mesmos | os mesmos |
| Falhas no Bowtie, 5 drafts | 2 de 5.266 (versão 0.47.0) | 0 de 5.266 | 0 de 5.266 |
| Cliente HTTP | sim, por padrão; removível | não | não |
| Lê `file://` por padrão | sim; removível | **sim** | não |
| Erro estruturado | `ValidationErrorKind` | `ErrorKind` | só texto |
| Idioma das mensagens | inglês | inglês | inglês |
| Resolve `$ref` na saída | `dereference()`, `bundle()` | não encontrado | não encontrado |
| Regex com lookahead | sim | não | sim |
| Crates na árvore **[experimento]** | 59 (136 com o padrão) | 56 | 16 |
| Executável mínimo **[experimento]** | 2,53 MB (4,53 MB com o padrão) | 1,52 MB | 2,26 MB |

Referência do tamanho: o mesmo programa só com `serde_json` tem 0,15 MB e 6 crates. As contagens incluem o próprio programa e as macros de compilação.

Fontes da tabela: API do crates.io ([jsonschema](https://crates.io/api/v1/crates/jsonschema), [boon](https://crates.io/api/v1/crates/boon), [corvus](https://crates.io/api/v1/crates/corvus-json-schema)); READMEs de [jsonschema](https://docs.rs/crate/jsonschema/0.66.1/source/README.md), [boon](https://docs.rs/crate/boon/0.6.1/source/README.md) e [corvus](https://docs.rs/crate/corvus-json-schema/0.2.2/source/README.md); relatórios do Bowtie citados abaixo.

Outras crates vistas e não aprofundadas: [`valico` 4.0.0](https://crates.io/crates/valico) (maio de 2023) e [`jsonschema-valid` 0.5.2](https://crates.io/crates/jsonschema-valid) (novembro de 2023, MPL-2.0), ambas sem versão nova há mais de três anos.

### Conformidade

O Bowtie roda a mesma bateria de testes em todas as implementações. Dados de 20/12/2026: [2020-12](https://bowtie.report/draft2020-12.json), [2019-09](https://bowtie.report/draft2019-09.json), [draft 7](https://bowtie.report/draft7.json), [draft 6](https://bowtie.report/draft6.json) e [draft 4](https://bowtie.report/draft4.json).

- As únicas falhas são de `jsonschema`, no 2020-12, em um caso raro de `$ref` para `$dynamicAnchor`.
- O Bowtie testou a versão [0.47.0](https://bowtie.report/implementations.json) de `jsonschema`, não a atual. A 0.66.1 passou nesse caso **[experimento]**. O restante da bateria não foi repetido com ela.
- A [versão atual do padrão](https://json-schema.org/specification) é a 2020-12.

### Maturidade

- **`jsonschema`:** muito ativa. Teve [25 versões entre 10/09 e 14/12/2026](https://crates.io/crates/jsonschema/versions) e um [guia de migração](https://github.com/Stranger6667/jsonschema/blob/master/MIGRATION.md) extenso. O [changelog](https://github.com/Stranger6667/jsonschema/blob/master/CHANGELOG.md) registra mudanças incompatíveis. Fixar a versão reduz esse custo.
- **`boon`:** sem versão nova da crate desde janeiro de 2025, mas o [repositório](https://github.com/santhosh-tekuri/boon) recebeu commits em novembro de 2026.
- **`corvus-json-schema`:** a [primeira versão é de 01/10/2026](https://crates.io/crates/corvus-json-schema/versions). Pouco uso público até agora.

### Mensagens e tradução

Nenhuma das três oferece tradução no código consultado. O que muda é o esforço para traduzir:

- **`jsonschema`** expõe [`ValidationErrorKind`](https://docs.rs/jsonschema/0.66.1/jsonschema/error/enum.ValidationErrorKind.html), com os dados de cada erro (limite, opções, propriedade ausente). Dá para montar a mensagem em português sem interpretar texto.
- **`boon`** expõe [`ErrorKind`](https://docs.rs/boon/0.6.1/boon/enum.ErrorKind.html), com valor obtido e esperado.
- **`corvus-json-schema`** devolve [`SchemaResult`](https://docs.rs/crate/corvus-json-schema/0.2.2/source/src/results.rs) com a mensagem em texto e os caminhos. Traduzir exigiria partir do caminho da palavra-chave e reler o schema.

Exemplos para o mesmo erro **[experimento]**:

| Crate | Mensagem |
|---|---|
| `jsonschema` | `-3 is less than the minimum of 0` |
| `boon` | `must be >=0, but got -3` |
| `corvus-json-schema` | `The value was expected to be greater than or equal to '0'` |

Em `anyOf`, a mensagem de `jsonschema` só diz que nenhuma alternativa serviu; os motivos ficam no campo `context`. `boon` já lista os motivos **[experimento]**.

### Pontos de atenção

- **Schema inválido:** `jsonschema` e `boon` recusam um schema malformado antes de validar. As mensagens são pouco claras: para `"type": "strng"`, uma fala em `anyOf` e a outra só diz que não confere com o metaschema **[experimento]**.
- **Regex:** `boon` usa a crate `regex`, [sem lookaround](https://github.com/santhosh-tekuri/boon/issues/19), e recusou um schema com `(?=...)` **[experimento]**.
- **`format`:** no 2020-12, as crates `jsonschema` e `boon` não acusaram um e-mail inválido sem ligar a opção própria **[experimento]**. O usuário pode estranhar.
- **Referência circular sem conteúdo** (`a` → `b` → `a`): `boon` acusa o ciclo; `jsonschema` aceita o documento em silêncio **[experimento]**. A [especificação, §9.4.1](https://json-schema.org/draft/2020-12/json-schema-core#section-9.4.1), trata o comportamento como indefinido.
- **Efeito no resto do programa:** `jsonschema` liga `float_roundtrip` em `serde_json`, e `corvus-json-schema` liga também `preserve_order` ([manifesto](https://docs.rs/crate/corvus-json-schema/0.2.2/source/Cargo.toml)). O Cargo [unifica as features](https://doc.rust-lang.org/cargo/reference/features.html#feature-unification), então isso vale para o aplicativo inteiro.

### Desempenho

Medianas de 5 execuções, em uma máquina e com um schema simples **[experimento]**. Servem de ordem de grandeza.

| Etapa | 0,9 MB (5 mil itens) | 9,5 MB (50 mil itens) |
|---|---|---|
| `serde_json`: texto para `Value` | 14,7 ms | 230 ms |
| `jsonc-parser`: texto para árvore com posições | 10,2 ms | 171 ms |
| `jsonschema`: compilar o schema | 0,03 ms | 0,2 ms |
| `jsonschema`: listar todos os erros | 1,0 ms | 28,6 ms |
| `boon`: validar | 4,1 ms | 67,2 ms |

Nesse caso, ler o texto custa mais que validar. Em arquivos grandes, a soma passa do tempo de um quadro da interface, o que pede espera após a digitação e trabalho fora da thread da interface. `corvus-json-schema` não foi medida.

O README de `jsonschema` afirma ser [4,3 a 114 vezes mais rápida que `boon`](https://docs.rs/crate/jsonschema/0.66.1/source/README.md) na maioria dos cenários; é medição dos próprios autores.

## `$ref`

### Impedir acesso à rede

A especificação diz que implementações [não devem presumir uma operação de rede](https://json-schema.org/draft/2020-12/json-schema-core#section-8.2.3) ao encontrar um URI. Bloquear por padrão segue o padrão.

| Crate | Como bloquear |
|---|---|
| `jsonschema` | `default-features = false` remove `resolve-http` e `resolve-file` ([features](https://docs.rs/crate/jsonschema/0.66.1/source/Cargo.toml)). [`.offline()`](https://docs.rs/jsonschema/0.66.1/jsonschema/struct.ValidationOptions.html#method.offline) recusa toda busca, mesmo com as features ligadas. |
| `boon` | Não há cliente HTTP. O carregador padrão registra [`file://`](https://docs.rs/crate/boon/0.6.1/source/src/loader.rs); `use_loader` o substitui. |
| `corvus-json-schema` | Nada é buscado sem um [`resolve_document`](https://docs.rs/crate/corvus-json-schema/0.2.2/source/src/options.rs) fornecido pelo aplicativo. |

Resultados **[experimento]**:

- `jsonschema` sem features e `corvus-json-schema` recusaram `https://` e `file://`.
- `boon`, com a configuração padrão, **leu um arquivo local** indicado no schema.
- Nas features padrão, `jsonschema` inclui `reqwest`, `rustls`, `hyper` e `tokio`. Sem elas, nenhum desses aparece na árvore.

**Risco:** se outra crate do projeto depender de `jsonschema` com as features padrão, a unificação do Cargo religa o HTTP. Usar `.offline()` e conferir a árvore no CI cobre os dois lados.

Permitir `$ref` remoto com autorização do usuário continua possível: `jsonschema` aceita um [recuperador próprio](https://docs.rs/jsonschema/0.66.1/jsonschema/struct.ValidationOptions.html#method.with_retriever), e as outras têm ganchos equivalentes.

### Recursão e substituição de `$ref`

- As crates `jsonschema` e `boon` validaram um schema recursivo e apontaram o erro no nível certo **[experimento]**.
- `jsonschema::dereference()` troca cada `$ref` pela definição e [mantém as referências circulares](https://docs.rs/jsonschema/0.66.1/jsonschema/fn.dereference.html). Um schema recursivo, portanto, continua com `$ref` e `$defs` após "resolver" **[experimento]**.
- **Crescimento exponencial [experimento]:** 18 definições encadeadas, cada uma citando a anterior duas vezes, levaram 1,4 KB a 33,8 MB em 1,3 s. Cada definição extra dobra o resultado. A função não mostra limite de tamanho no [código](https://docs.rs/crate/jsonschema/0.66.1/source/src/dereferencer.rs).
- A especificação avisa que [remover referências nem sempre é seguro](https://json-schema.org/draft/2020-12/json-schema-core#appendix-B.2). O [changelog](https://github.com/Stranger6667/jsonschema/blob/master/CHANGELOG.md) traz correções recentes nessa função.
- `bundle()` é diferente: junta os schemas externos em um documento, sem expandir.

Com `boon` ou `corvus-json-schema`, substituir `$ref` seria código próprio. O arquivo equivalente em `jsonschema` serve de medida do problema: âncoras, `$id` aninhado, irmãos de `$ref` por draft e ciclos.

## Gerar schema a partir dos dados

| Opção | Versão, data, licença | Saída | Ressalvas |
|---|---|---|---|
| [`schemars`](https://crates.io/crates/schemars/1.2.3) | 1.2.3, 12/10/2026, MIT | JSON Schema 2020-12 | Ver abaixo. 15 crates, +36 KB **[experimento]** |
| [`genson-core`](https://crates.io/crates/genson-core/1.4.0) | 1.4.0, 26/10/2026, MIT | JSON Schema | Voltada a lotes de registros. Traz `rayon`, `simd-json` e `mimalloc` ([manifesto](https://docs.rs/crate/genson-core/1.4.0/source/Cargo.toml)) |
| [`genson-rs`](https://crates.io/crates/genson-rs/0.2.0) | 0.2.0, 26/05/2024, Apache-2.0 no arquivo de licença | JSON Schema | Parada desde 2024. Traz `clap`, `rayon` e `mimalloc` |
| [`drivel`](https://crates.io/crates/drivel/0.3.2) | 0.3.2, 07/06/2025, MIT | JSON Schema 2020-12 | É uma ferramenta de linha de comando. Traz `clap`, `rayon` e `jemallocator` ([manifesto](https://docs.rs/crate/drivel/0.3.2/source/Cargo.toml)) |
| [`infer-schema`](https://crates.io/crates/infer-schema/0.1.0) | 0.1.0, 13/12/2026, MIT OR Apache-2.0 | **estrutura própria**, não JSON Schema | Uma semana de vida. Une itens de array; a conversão seria nossa |
| [`json-schema-profiler`](https://crates.io/crates/json-schema-profiler/0.0.2) | 0.0.2, 08/12/2026, MIT | JSON Schema | Declara-se experimental. Exige `jsonschema` `=0.65.0` e liga `arbitrary_precision` ([manifesto](https://docs.rs/crate/json-schema-profiler/0.0.2/source/Cargo.toml)) |
| [`schema_analysis`](https://crates.io/crates/schema_analysis/0.7.0) | 0.7.0, 11/04/2026, MIT OR Apache-2.0 | via integração com `schemars` | Não testada |

**`schemars`** existe para gerar schema de tipos Rust, mas [`schema_for_value!`](https://docs.rs/schemars/1.2.3/schemars/macro.schema_for_value.html) aceita um valor. Com um documento de teste **[experimento]**:

- Copiou o **documento inteiro** para `examples`. Seria preciso remover, por tamanho e por privacidade.
- Não gerou `required`.
- Objetos diferentes no mesmo array viraram alternativas de `anyOf`, em vez de um objeto com campos opcionais.
- `null` virou `true` (aceita qualquer valor).

**Escrever o próprio:** o núcleo é percorrer o documento, registrar tipos e unir os itens de cada array. Como medida, a `genson-rs` inteira tem [cerca de 1.400 linhas](https://docs.rs/crate/genson-rs/0.2.0/source/src/), com linha de comando e leitura paralela. O trabalho está nas regras: o que é obrigatório, inteiro contra número, `null`, array vazio e detecção de formatos.

## Gerar dados de exemplo a partir do schema

| Opção | Versão, data, licença | Ressalvas |
|---|---|---|
| [`specmock-core`](https://crates.io/crates/specmock-core/0.1.2) | 0.1.2, 16/10/2026, Apache-2.0 | Feita para OpenAPI. Função pública `generate_json_value(schema, seed)`. Depende de `jsonschema` 0.58.6, o que **duplica** a crate se usarmos a 0.66 ([manifesto](https://docs.rs/crate/specmock-core/0.1.2/source/Cargo.toml)) |
| [`json-schema-faker`](https://crates.io/crates/json-schema-faker/0.1.0) | 0.1.0, 03/03/2026, MIT | Embute a biblioteca JavaScript em WebAssembly, com `wasmtime`. Conflita com "Rust nativo puro" e com binário enxuto ([README](https://docs.rs/crate/json-schema-faker/0.1.0/source/README.md)) |
| [`drivel`](https://docs.rs/crate/drivel/0.3.2/source/README.md) | 0.3.2 | Gera a partir dos **dados**, não de um JSON Schema |
| [`fake`](https://crates.io/crates/fake/5.1.0) | 5.1.0, 16/03/2026, MIT OR Apache-2.0 | Gera valores soltos (nome, e-mail). Não lê schema |
| [`rand_regex`](https://crates.io/crates/rand_regex/0.19.0) | 0.19.0, 24/02/2026, MIT | Peça auxiliar: texto que atende a um `pattern` |

`specmock-core` em 50 sementes por schema, com o resultado conferido por `jsonschema` **[experimento]**:

| Schema | Válidos |
|---|---|
| Objeto com `required`, limites, `pattern`, `enum`, `minItems` | 50/50 |
| `const`; `type` em lista | 50/50 |
| `exclusiveMinimum` | 46/50 |
| `multipleOf` | 6/50 |
| `uniqueItems` | 3/50 |
| `$ref` local, sem resolver antes | 0/50 |
| `allOf` com dois objetos | 0/50 |
| `if`/`then` | 0/50 |

A crate tem um resolvedor de `$ref` separado, que não foi testado.

**Escrever o próprio:** casos simples são diretos. `allOf`, `not`, `if`/`then`, `oneOf` e `pattern` combinado com tamanho não têm solução geral simples. Dois apoios reduzem o risco: um limite de profundidade para `$ref` recursivo e **validar o resultado** com o próprio validador, avisando quando não atender. A `specmock-core` dá a medida: [cerca de 1.700 linhas](https://docs.rs/crate/specmock-core/0.1.2/source/src/faker.rs) com testes, e ainda com essas falhas.

## Do erro ao Texto e ao Diagrama

Os três validadores devolvem JSON Pointer ([RFC 6901](https://www.rfc-editor.org/rfc/rfc6901)), como `/filhos/0/nome`. O mesmo ponteiro pode servir aos dois painéis:

```mermaid
flowchart LR
    T[Texto] --> P[Parser com posições]
    P --> V[Validador]
    V --> E[Erro com JSON Pointer]
    E --> S[Trecho no Texto]
    E --> C[Campo ou Nó no Diagrama]
    P -. ponteiro para trecho .-> S
```

### Para onde o ponteiro aponta

O ponteiro nem sempre é o Campo com problema **[experimento]**:

| Erro | `jsonschema` e `boon` | `corvus-json-schema` | Consequência |
|---|---|---|---|
| Tipo, limite, `enum` | o valor | o valor | Marca o Campo |
| `required` | o **objeto** | a propriedade **ausente** (`/email`) | Não há trecho nem Campo; resta marcar o Nó ou a chave `{` |
| `additionalProperties` | o **objeto**, com os nomes no erro | a propriedade sobrando | Com as duas primeiras, montar o ponteiro a partir do nome |

Outros cuidados:

- `/` e `~` em chaves são escritos `~1` e `~0` no ponteiro. As três crates escapam esses caracteres.
- Um item simples de array (`/tags/1`) não é Campo no vocabulário do projeto; depende de como o Diagrama mostra arrays.
- O ponteiro do erro pode cair em algo **Recolhido**; o aviso precisa subir para o Campo visível.
- Com chaves repetidas, `serde_json` fica com a última **[experimento]**. O índice de posições deve seguir a mesma regra.

### De onde tirar a posição

`serde_json::Value` não guarda posições. Alternativas:

| Opção | Versão, data, licença | Observação |
|---|---|---|
| [`jsonc-parser`](https://crates.io/crates/jsonc-parser/0.34.2) | 0.34.2, 04/12/2026, MIT | Árvore com trecho de cada valor e propriedade. Sem dependências obrigatórias ([manifesto](https://docs.rs/crate/jsonc-parser/0.34.2/source/Cargo.toml)). O padrão é **permissivo**: aceita comentários, vírgula sobrando e aspas simples ([código](https://docs.rs/crate/jsonc-parser/0.34.2/source/src/parse_to_ast.rs)); é preciso desligar tudo |
| [`json-syntax`](https://crates.io/crates/json-syntax/0.13.1) | 0.13.1, 19/10/2026, MIT/Apache-2.0 | Estrito, com [mapa de posições](https://docs.rs/crate/json-syntax/0.13.1/source/src/code_map.rs). Exige Rust 1.96 |
| [`json-spanned-value`](https://crates.io/crates/json-spanned-value/0.2.2) | 0.2.2, 10/10/2020, Apache-2.0 OR MIT | Parada há seis anos |
| [`tree-sitter-json`](https://crates.io/crates/tree-sitter-json/0.24.8) | 0.24.8, 11/11/2024, MIT | Gramática para `tree-sitter`. Não testada |

Converter `/p/a~1b/1` no trecho exato do texto com `jsonc-parser` exigiu cerca de dez linhas **[experimento]**.

Há um caminho sem conversão dupla: `jsonschema` valida representações próprias por meio do [trait `Json`](https://docs.rs/jsonschema/0.66.1/jsonschema/json/trait.Json.html), e `corvus-json-schema` tem o trait `Instance`. O modelo do Documento poderia ser validado diretamente. Não foi testado.

### Enquanto o texto está incompleto

Durante a digitação o texto costuma ser JSON inválido. `serde_json` e `jsonc-parser` devolvem erro, sem árvore parcial, e aí não há o que validar. É preciso definir o que acontece com os avisos anteriores nesse intervalo.

## Riscos para a decisão

1. **Tamanho:** o validador soma de 1,4 a 2,4 MB a um executável mínimo, sem HTTP. Parte disso pode ser compartilhada com outras crates que usem `regex`.
2. **Instabilidade:** `jsonschema` publica com muita frequência; `boon` quase não publica; `corvus-json-schema` é nova.
3. **Dados de exemplo:** é o item com menos apoio pronto. Cobertura completa do padrão não é realista; o escopo precisa de limite.
4. **Expansão de `$ref`:** precisa de limite de tamanho e de execução fora da thread da interface.
5. **Privacidade:** usar `schemars` sem remover `examples` gravaria os dados do usuário no schema.

## Perguntas em aberto

1. Quais drafts a interface promete? Os três validadores cobrem do 4 ao 2020-12.
2. `$ref` para arquivo local fica bloqueado, pede autorização ou só vale dentro da pasta do schema?
3. `$ref` remoto: sempre recusado, ou com autorização explícita?
4. O que "Resolver `$ref`" mostra em schema recursivo: mantém o `$ref` com aviso ou recusa?
5. No schema gerado, todo Campo presente vira obrigatório?
6. Quais palavras-chave os dados de exemplo precisam atender, e o que fazer quando o resultado não passa na validação?
7. Marcar erros no Texto e no Diagrama, indo além do que a página do ToDiagram descreve?
8. As mensagens serão traduzidas? Se sim, o erro estruturado pesa na escolha da crate.
9. O modelo do Documento guardará posições? Isso decide se a validação precisa de um segundo parser.
10. Onde fica a ligação entre Documento e schema, já que não há nuvem: arquivo ao lado, campo `$schema` ou só a sessão?

## O que não foi confirmado

- Bateria completa do Bowtie com `jsonschema` 0.66.1.
- Desempenho de `corvus-json-schema` e comportamento dela com schemas recursivos.
- Qualidade do schema gerado por `genson-core`, `genson-rs`, `drivel` e `json-schema-profiler`: só manifesto e documentação foram lidos.
- Ponteiro devolvido em `propertyNames`, `dependentRequired` e `unevaluatedProperties`.
- Comportamento real do ToDiagram com `$ref` remoto ou recursivo: a documentação não trata disso.

## Como os experimentos foram feitos

Programas descartáveis, fora do repositório, em Windows 11 com Rust 1.96.0.

- **Tamanho:** um executável por crate, que lê schema e documento e lista os erros. Perfil `release` com `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"` e `strip = true`. `schemars` usou `default-features = false` com `std`; `jsonschema`, as features indicadas.
- **Contagem de crates:** `cargo tree -e normal`, sem repetição.
- **Comportamento e tempo:** perfil `release` padrão, versões fixadas com `=`. Outros processos estavam ativos na máquina durante a medição.
- **Bowtie:** contagem feita sobre os arquivos JSON publicados, comparando resultado esperado e obtido por teste.
