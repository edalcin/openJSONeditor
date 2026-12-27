---
type: Specification
title: JSON Schema
description: Associação de schema ao Documento, validação com Violações, geração de schema e resolução de $ref, sem rede.
tags: [especificacao, marco-2, json-schema]
---

# JSON Schema

Três ferramentas: validar, gerar schema e resolver `$ref`. Nenhuma acessa a rede.

## Associação

- O schema é um arquivo no disco ou uma aba aberta, inclusive não salva. Para usar um schema colado, cola-se em uma aba nova.
- O schema é escolhido pelo botão à direita na barra de estado, que mostra o nome do schema em uso, ou por "JSON Schema" no menu principal: um arquivo, ou uma das abas abertas. O mesmo menu abre o schema, liga ou desliga a validação e remove a associação. Escolher um schema liga a validação.
- A associação (caminho do **Documento** e caminho do schema) fica no perfil. Não se guarda cópia do schema. Uma aba sem arquivo usada como schema é lembrada na sessão e, depois de salva, vale o arquivo dela.
- **`$schema` do Documento** com caminho local (relativo ao Documento ou `file://`) associa sozinho quando não há associação manual, que prevalece. Com URL `https`, há só uma indicação discreta de schema remoto não carregado, sem **Violação**. A URL de uma versão do JSON Schema não conta: ela diz que o Documento é um schema. Um caminho de rede (`\\servidor\pasta`) conta como remoto, a não ser no compartilhamento em que o Documento está: só tentar abri-lo já faria o Windows se identificar ao servidor. O usuário ainda pode escolher um schema na rede.
- **Versões:** drafts 4, 6, 7, 2019-09 e 2020-12, escolhidos pelo `$schema` do próprio schema. Sem declaração, vale 2020-12. Uma versão desconhecida também vale como 2020-12, com um **Aviso**.
- Uma mudança no schema, na aba dele ou por outro programa, revalida o Documento.

## `$ref`

- Local: resolvido em relação ao arquivo do schema, em qualquer pasta. Se o arquivo estiver aberto em uma aba, vale o texto da aba, mesmo não salvo. Se o schema tem um `$id` `https`, uma referência relativa a ele é procurada na pasta do arquivo.
- Remoto (`https`, ou um caminho de rede fora do compartilhamento do schema): não é carregado e gera um **Aviso**. O que depende dele não é validado.

## Validação

- Sempre em segundo plano, sem bloquear a edição. Quando ela roda: [Metas de desempenho](./qualidade-e-aceite.md#metas-de-desempenho).
- **No Texto:** sublinhado no trecho do valor, com dica no idioma da interface. Em um objeto ou array, só na abertura. Uma chave não aceita é sublinhada nela mesma.
- **No Diagrama:** marca só o **Campo** afetado; em `required`, marca o **Nó**. Se o alvo estiver recolhido, marca o Campo visível que o recolhe. De longe, sem o texto, marca o começo da linha.
- **Na Árvore e na Tabela:** marca a linha ou a célula. Um ramo recolhido e uma célula com objeto ou array também respondem pelo que contêm. Um objeto da Tabela é marcado no número da linha.
- **Na barra:** indicador com contagem e lista clicável que leva ao local. A lista abre acima da barra, com os Avisos do schema antes das Violações. Nela, as setas passam pelas linhas, levando a Seleção junto, `Enter` vai ao local e `Esc` fecha.
- **Limites:** até 1000 Violações são mostradas, e o indicador diz que há mais. Com mais de 512 níveis, o Documento não é validado, e o indicador informa isso.
- **Com Erro:** entra em pausa. O **Texto** fica sem sublinhados, o Diagrama congelado mantém suas marcas e o indicador mostra "em pausa".
- **Schema ausente, com Erro ou inválido:** o indicador mostra o problema e leva ao trecho dele no schema, e o Documento fica sem marcas.
- Pode ser desligada por Documento. O perfil lembra disso e mantém a associação.

## Criar um Documento a partir deste

- "Gerar schema deste Documento" e "Resolver os $ref deste Documento" ficam no menu do schema, na barra de estado e no menu principal. Com **Erro**, ficam desabilitadas.
- As duas rodam em segundo plano, com o andamento na barra de estado, uma por vez em cada aba. Fechar a aba cancela.
- O resultado abre em uma aba nova não salva, com recuo de dois espaços e sem comentários. As chaves seguem a ordem do original. O Documento de origem não muda, nem o schema associado a ele.
- Se o resultado passar de 50 MB ou de 512 níveis, a ação para com aviso e nada é aberto. Entre 5 e 50 MB, valem os [limites de tamanho](./documento.md#limites-de-tamanho).

## Gerar schema

- Draft 2020-12, com tipos inferidos. Um número escrito sem fração nem expoente é `integer`; se há dos dois, vale `number`.
- Em objetos, as chaves presentes vão em `required`.
- Itens de array são fundidos em um só schema, com a união das chaves; `required` só leva as presentes em todos os itens. Tipos diferentes viram uma lista de tipos.
- Um array vazio não ganha `items`.
- Sem `examples`, `enum` nem formatos.
- Um schema tem cerca do dobro dos níveis do Documento, e só é aceito para validar com até 128. O de um Documento com mais de uns 60 níveis abre, mas não serve à validação.

## Resolver `$ref`

- O Documento é tratado como um schema, e cada `$ref` local dá lugar ao que ele aponta. O resultado aceita e recusa o mesmo que o original e não depende de outros arquivos.
- Recursões ficam como `$ref`. A que vem de outro arquivo ganha um lugar em `$defs` (`definitions` até o draft 7).
- Um `$ref` remoto fica, com a URL completa, e um aviso diz quantos ficaram.
- **Regras ao lado do `$ref`:** até o draft 7, ele as anula, e elas saem. Nas versões seguintes, o alvo entra em um `allOf` junto delas. Se ao lado só há anotações, como `title` e `description`, elas substituem as do alvo.
- `$dynamicRef` e `$recursiveRef` são resolvidos como se o Documento fosse o schema mais externo.
- Sem nenhum `$ref`, ou se um deles não pode ser lido ou não tem alvo, um aviso diz o motivo e nada é aberto.

## Crate

`jsonschema` com `default-features = false`, sem cliente HTTP, com versão fixada e carregador próprio para arquivos locais e abas.

## Histórico

Tickets: [escopo do JSON Schema](https://github.com/edalcin/openJSONeditor/issues/16), [desempenho e testes](https://github.com/edalcin/openJSONeditor/issues/25).
