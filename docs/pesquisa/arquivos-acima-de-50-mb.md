---
type: Research
title: Limites técnicos para arquivos com mais de 50 MB
description: O que impede ou encarece abrir, editar e salvar Textos de 54 MB e 278 MB no editor do GPUI Kit, no gpui e na core, com contas de memória, o que se pode desligar e a viabilidade de cada caso.
tags: [desempenho, memoria, editor, gpui-kit, tree-sitter, arquivos-grandes]
---

# Limites técnicos para arquivos com mais de 50 MB

Pesquisa do ticket [#55](https://github.com/edalcin/openJSONeditor/issues/55), feita em 2026-12-23 sobre o commit `7e65838`. Responde pela leitura do código. Nada foi medido: não houve benchmark nem execução do aplicativo.

| | Arquivo de 54 MB | Arquivo de 278 MB |
|---|---|---|
| Linhas | 2,4 milhões | 8,4 milhões |
| Valores | 2 milhões | 6,8 milhões |
| **Nós** | 344 mil | 1,27 milhão |

## Conclusão

| | Só Texto | Texto com Diagrama |
|---|---|---|
| **54 MB** | **Viável.** Basta subir o teto para abrir. Recomendado também desligar o tree-sitter e esperar uma pausa antes de reanalisar. | **Viável com mudanças:** não refazer o Diagrama a cada tecla e trocar as buscas lineares por um índice espacial. |
| **278 MB** | **Viável com mudanças:** as duas acima e menos cópias do Texto ao analisar e salvar. | **Em aberto.** Nenhum limite fixo impede e a memória é calculável, mas a fluidez só se conhece testando. Se falhar, resta mostrar o Diagrama de uma parte do Documento. |

- **O único limite fixo que barra os dois arquivos é nosso:** `TAMANHO_MAXIMO`, de 50 MiB **[F]**. O próximo é de 4 GiB.
- **Digitar não percorre o Texto na thread da interface**, com a busca fechada. A exceção é uma comparação de Ropes feita pelo realce após cada pausa **[F]**.
- **O maior consumo é o tree-sitter**, e a API pública permite desligá-lo. Depois vem a estrutura por linha do editor, que não se desliga **[E]**.
- **Repouso, só Texto:** hoje, cerca de 1,0 a 1,7 GB (54 MB) e 3,8 a 6,2 GB (278 MB). Com as mudanças recomendadas, cerca de 0,33 GB e 1,26 GB **[E]**.
- **O maior risco que sobra é o congelamento ao abrir:** a Rope e a estrutura de linhas são montadas na thread da interface **[F]**. A duração é desconhecida **[D]**.

## Como ler

- **[F]**: fato lido no código, com arquivo e linha.
- **[E]**: estimativa. Os tamanhos das estruturas em Rust vieram de `size_of` sobre cópias delas; os do tree-sitter, de cálculo à mão. O resto é multiplicação.
- **[D]**: dúvida que só o teste com o aplicativo instalado resolve.

MB é 10⁶ bytes e MiB é 2²⁰. Caminhos sem crate são deste repositório. Os demais são das versões fixadas no `Cargo.lock`:

| Prefixo | Origem |
|---|---|
| `base:` | `gpui-base` 1.0.0, a partir de `src/input/` |
| `comp:` | `gpui-component` 1.0.0, a partir de `src/` |
| `ropey:` | `ropey` 2.0.0-beta.1, a partir de `src/` |
| `sum:` | `gpui_sum_tree` 0.3.0, a partir de `src/` |
| `ts:` | `tree-sitter` 0.27.3, a partir de `src/` |

## Limites fixos

| Limite | Valor | Efeito nos dois arquivos |
|---|---|---|
| Teto de abertura (`crates/core/src/arquivo.rs:13`) | 50 MiB (52,4 MB) | **Barra os dois.** |
| Posições da análise em `u32` (`crates/core/src/analise.rs:165-170`) | 4 GiB | Nenhum. |
| Posições do tree-sitter em `u32` (`ts:length.h`) | 4 GiB | Nenhum. |
| Profundidade da análise | 512 | Nenhum pelo tamanho; o leitor não usa recursão. |
| Limites do Diagrama (`crates/core/src/projecao.rs:88-89`) | 5 MiB e 50 mil Nós | O Diagrama começa desligado. `Limite::de` para no tamanho, sem contar os Nós (`:106-117`). |
| Numeração de linhas (`base:base/element.rs:121-123`) | 9 dígitos, até 999.999.999 | Nenhum. |
| Realce por linha (`base:base/element.rs:120`, `:3749`) | 10.000 bytes | Linha maior fica sem cor. Só importa em JSON compactado. |
| Análise síncrona do tree-sitter (`comp:highlighter/input_adapter.rs:42`) | 256 KiB | Acima disso roda em segundo plano. |
| Texto completo para acessibilidade (`base:base/a11y_text.rs:25-28`) | 1 MiB | O leitor de tela recebe só um trecho de até 4 KiB em volta do cursor. Já é assim em qualquer Texto acima de 1 MiB. |
| Desfazer (`base:base/undo_manager.rs:9-10`) | 1000 transações, 1000 mudanças em cada | Não há teto em bytes. |

A documentação do editor diz que ele "handles large text up to about 50K lines" (`base:base/state.rs:16203-16205`). É orientação, não trava **[F]**. Os arquivos têm 48 e 168 vezes isso, portanto estão fora do uso que os autores prometem.

## Cópias do Texto inteiro

| Momento | O que acontece | Thread |
|---|---|---|
| Ler | `Vec` crescente; em UTF-8 sem BOM, a `String` reaproveita o `Vec` (`crates/core/src/arquivo.rs:86-117`) | segundo plano |
| Abrir | `String` copiada para a `SharedString` (`smol_str` 0.3.7, `lib.rs:469-474`) e desta para a Rope (`base:base/state.rs:1780-1790`): **2 cópias**, até 2 versões ao mesmo tempo | **interface** |
| Analisar | `texto.to_string()` a cada mudança, sem espera (`crates/app/src/documento.rs:145-152`, `:383-388`). A `String` fica guardada em `Conteudo` (`crates/core/src/conteudo.rs:8-11`): **1 cópia permanente**, 2 durante a reanálise | segundo plano |
| Salvar | `to_string()` e depois `codificar`, que faz `to_vec()` (`crates/app/src/documento.rs:217`, `crates/core/src/arquivo.rs:136`): **2 cópias** | segundo plano |
| Buscar | `to_string()` e varredura completa ao abrir a busca e a cada edição com ela aberta (`base:editor/search.rs:321-323`, `:485-509`) | **interface** |
| Substituir todos | O Documento inteiro vira uma só troca (`base:editor/search.rs:316`) e entra no histórico: até 2× o Texto por passo | **interface** |

Outros pontos:

- **`to_string()` não reserva o tamanho.** A Rope usa o `Display` genérico (`ropey:shared_impl.rs:1335`), que acrescenta pedaço a pedaço **[F]**. A capacidade cresce por duplicação e pode chegar a 2× o Texto **[E]**. `String::from(&rope)` reserva o tamanho exato (`ropey:shared_impl.rs:1283-1289`). A correção é de uma linha em cada ponto.
- **A cópia não pode ser cancelada.** O cancelamento só é consultado dentro da análise, a cada 4096 itens (`crates/core/src/analise/leitor.rs:15`). Digitar sem parar em 278 MB repete a cópia e o começo da análise **[F]**.
- **A troca de Documento soma os dois.** O painel novo é montado antes de o antigo ser solto (`crates/app/src/janela.rs:155`) **[F]**. Trocar um arquivo grande por outro soma a memória de ambos.
- **Salvar pede espaço livre em disco** igual ao arquivo, para o temporário (`crates/core/src/arquivo.rs:147-228`) **[F]**.

## Memória

### Por linha e por valor

| Estrutura | Tamanho | Origem |
|---|---|---|
| Rope | cerca de 1,1 byte por byte de Texto | Folhas de 1024 bytes (`ropey:tree/mod.rs:12`) e nós internos |
| Linhas do editor (`SumTree`) | **cerca de 113 bytes por linha** | `LineItem` e `LineSummary` têm 48 bytes cada e ambos são guardados (`base:editor/display_map/text_wrapper.rs:406-451`, `sum:sum_tree.rs:1422-1434`); 12 por folha |
| `Item` da análise | **28 bytes por valor** | `crates/core/src/analise.rs:45-53`; o `Vec` dobra de capacidade ao crescer |
| Árvore do tree-sitter | **cerca de 300 a 650 bytes por valor** | Nó de 80 bytes mais 8 por filho (`ts:subtree.h`, `ts:subtree.c:504`). Um membro de objeto gera `pair`, chave, valor e nós de repetição |

A faixa do tree-sitter é larga porque depende do formato: um array de números custa menos; objetos com textos, mais. A sobra do alocador do Windows não entra em nenhuma conta.

### Conta para os dois arquivos **[E]**

| Parcela | 54 MB | 278 MB | Dá para evitar? |
|---|---|---|---|
| Rope | 59 MB | 306 MB | Não |
| Linhas do editor | 271 MB | 949 MB | Só mudando a dependência |
| Texto em `Conteudo` | 54 MB | 278 MB | Sim, com o Diagrama desligado |
| Itens da análise, pela capacidade | 59 MB | 235 MB | Sim, com o Diagrama desligado |
| **Repouso sem tree-sitter** | **0,44 GB** | **1,77 GB** | |
| Árvore do tree-sitter | 0,6 a 1,3 GB | 2,0 a 4,4 GB | Sim, pela API pública |
| **Repouso como está hoje** | **1,0 a 1,7 GB** | **3,8 a 6,2 GB** | |
| **Mínimo: Rope e linhas** | **0,33 GB** | **1,26 GB** | |

Acréscimos passageiros:

| Momento | 54 MB | 278 MB |
|---|---|---|
| Primeiro layout: `Vec<LineItem>` antes da `SumTree` | +115 MB | +403 MB |
| Reanálise: segundo `Conteudo` | +113 MB | +513 MB |
| Salvar: duas cópias | +108 MB | +556 MB |

As cópias feitas com `to_string()` podem reservar até o dobro do que está nas tabelas.

Com o Diagrama, estimando 200 bytes por Nó e 56 por Campo, somam-se até cerca de 0,18 GB e 0,64 GB com todos os **Lotes** abertos. Durante uma edição coexistem o antigo e o novo, portanto o dobro. O Diagrama inicial cria só o primeiro Lote de 100 de cada objeto ou array (`crates/core/src/projecao.rs:17`), e costuma ficar bem abaixo disso.

A meta atual é de 1,5 GB para um arquivo de 50 MB só no Texto (`docs/especificacao/qualidade-e-aceite.md`). O topo da faixa de hoje, 1,7 GB, já a ultrapassa por causa do tree-sitter.

## O que custa em cada operação

### Ao abrir, na thread da interface

1. As duas cópias até a Rope.
2. O primeiro layout percorre todas as linhas, monta o `Vec<LineItem>` e a `SumTree` (`base:editor/display_map/text_wrapper.rs:781-791`, `:1416-1432`). Isso ocorre mesmo com `soft_wrap(false)` **[F]**.

A segunda etapa se repete se mudar a fonte, o tamanho dela, a tabulação ou a quebra de linha (`text_wrapper.rs:684-695`, `:753-779`). Um zoom do Texto que altere a fonte pagaria esse custo a cada passo.

### A cada tecla

- **Na interface, sem busca aberta:** clones de Rope em tempo constante, troca logarítmica e atualização só das linhas tocadas (`base:base/state.rs:5218-5444`, `text_wrapper.rs:1433-1460`) **[F]**.
- **Em segundo plano:** cópia e análise do Texto inteiro, e o Diagrama inteiro se estiver ligado, mesmo acima do limite (`crates/app/src/documento.rs:116-121`) **[F]**.
- **Após 150 ms de pausa, na interface:** o realce compara Ropes (`comp:highlighter/input_adapter.rs:121`). A igualdade da `ropey` lê todos os bytes quando os tamanhos coincidem (`ropey:shared_impl.rs:1103-1147`) **[F]**. Some ao desligar o tree-sitter.
- **Ao digitar `"`, `{` ou `[`:** o fechamento automático tenta analisar o Documento por no máximo 5 ms (`comp:input/syntax_context.rs:42`). Se não termina, trata o cursor como fora de um texto entre aspas **[F]**. Não trava, mas pode fechar o par onde não devia.

### Rolagem e precisão

- A posição vertical usa `f64` (`base:base/state.rs:575-580`), feita para não perder precisão acima de 2²⁴ px **[F]**. Roda, teclado e desenho não são afetados.
- O `f32` fica na altura entregue à barra de rolagem (`base:base/element.rs:4541-4547`) **[F]**.
- Com fonte de 13 px, padrão do tema (`comp:theme/mod.rs:810`), e altura de 1,5 (`comp:input/editor.rs:14`), a linha tem 19,5 px. São 47 milhões de px no arquivo menor e 164 milhões no maior. O passo do `f32` é de 4 px e 16 px, menos de uma linha **[E]**.
- No maior arquivo, cada pixel da barra equivale a cerca de dez mil linhas em uma janela de 800 px. Arrastar serve para aproximar; "ir para a linha" e a busca são os caminhos precisos **[E]**.

### Diagrama

- O layout usa `f64` e só converte para `f32` depois de subtrair a posição da vista (`crates/app/src/diagrama/desenho.rs:44-50`). Não há perda de precisão **[F]**.
- **Cada quadro percorre todas as Conexões e todos os Nós** para achar os visíveis (`crates/app/src/diagrama/desenho.rs:34-40`, `crates/core/src/layout.rs:211-214`) **[F]**.
- **Cada movimento do mouse percorre os Nós** até achar o que está sob o cursor (`crates/core/src/layout.rs:217-218`) **[F]**.
- "Gerar mesmo assim" refaz também a análise (`crates/app/src/documento.rs:261-266`) **[F]**.

## O que se pode desligar

### Pela API pública

| Recurso | Como | Ganho |
|---|---|---|
| Realce por tree-sitter | Não chamar `.language("json")`, ou instalar uma fábrica própria com `set_highlighter_factory` (`base:base/state.rs:1250`) | 0,6 a 4,4 GB e a comparação linear |
| Fechamento automático | `.auto_close(false)` | A tentativa de 5 ms e o fechamento indevido |
| Dobra | `.folding(false)`, já em uso | Já obtido |
| Quebra de linha | `.soft_wrap(false)`, já em uso | Não evita a estrutura por linha |
| Busca | `.searchable(false)` | Evita a cópia na interface, mas tira a busca de quem mais precisa dela |
| Numeração | `.line_number(false)` | Desprezível; não há motivo |

**Prefira a fábrica que devolve `None`** a tirar `.language("json")`: a linguagem também escolhe as regras de pares do editor, cujo comportamento sem ela não foi verificado. O componente não substitui uma fábrica instalada pelo aplicativo (`base:base/state.rs:1261-1263`).

**As cores podem ser mantidas sem árvore.** O traço `InputHighlighter` é público (`base:editor/highlighting.rs:30-78`), e um realce próprio pode colorir só o trecho visível. JSON permite isso porque um texto entre aspas não atravessa linhas. É trabalho extra, não requisito para abrir os arquivos.

### Só mudando a dependência

- Os 113 bytes por linha e a montagem das linhas na interface.
- A cópia e a varredura síncronas da busca.
- Um teto em bytes para o desfazer.
- A comparação linear de Ropes no realce. Há uma alternativa em tempo constante, `ropes_are_instances` (`ropey:extra.rs:37`), que o editor não usa.

## Mudanças recomendadas

Em ordem de retorno pelo esforço:

1. **Subir `TAMANHO_MAXIMO`.** Sem isso nada abre.
2. **Não ligar o tree-sitter acima de um limiar.** Maior economia, em poucas linhas.
3. **Esperar uma pausa na digitação** antes de copiar e reanalisar, com espera maior em arquivos grandes.
4. **Trocar `to_string()` por `String::from(&rope)`** na análise e ao salvar.
5. **Evitar a cópia de `codificar` em UTF-8**, gravando a `String` ou, melhor, os pedaços da Rope em fluxo.
6. **Com o Diagrama desligado, guardar só o Erro ou os Avisos**, sem o Texto e os itens. Economiza 0,11 GB e 0,51 GB em repouso. Gerar o Diagrama já refaz a análise.
7. **Para o Diagrama grande:** índice espacial para Nós e Conexões, e atualização após uma pausa ou a pedido.

As cinco primeiras atendem o arquivo de 54 MB com folga. O de 278 MB pede também a sexta.

## Dúvidas que só o teste resolve

1. Quanto tempo a janela congela ao abrir cada arquivo.
2. Se a digitação continua fluida enquanto a análise roda em segundo plano.
3. Quanto a busca trava a interface no arquivo de 278 MB.
4. A memória real, que inclui a sobra do alocador e a parcela gráfica, e se ela cabe na máquina de uso.
5. Se o Diagrama com 344 mil e 1,27 milhão de Nós é utilizável, antes e depois do índice espacial.

Se o congelamento ao abrir for inaceitável, a saída é alterar o GPUI Kit ou trocar o editor em arquivos grandes. Vale testar antes de decidir.
