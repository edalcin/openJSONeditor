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
- A associação (caminho do **Documento** e caminho do schema) fica no perfil. Não se guarda cópia do schema.
- **`$schema` do Documento** com caminho local (relativo ao Documento ou `file://`) associa sozinho quando não há associação manual, que prevalece. Com URL `https`, há só uma indicação discreta de schema remoto não carregado, sem **Violação**.
- **Versões:** drafts 4, 6, 7, 2019-09 e 2020-12, escolhidos pelo `$schema` do próprio schema. Sem declaração, vale 2020-12.

## `$ref`

- Local: resolvido em relação ao arquivo do schema, em qualquer pasta. Se o arquivo estiver aberto em uma aba, vale o texto da aba, mesmo não salvo.
- Remoto (`https`): não é carregado e gera um **Aviso**.

## Validação

- Sempre em segundo plano, sem bloquear a edição. Quando ela roda: [Metas de desempenho](./qualidade-e-aceite.md#metas-de-desempenho).
- **No Texto:** sublinhado no trecho do valor, com dica no idioma da interface.
- **No Diagrama:** marca só o **Campo** afetado; em `required`, marca o **Nó**. Se o alvo estiver recolhido, marca o Campo visível que o recolhe.
- **Na Árvore e na Tabela:** marca a linha ou a célula.
- **Na barra:** indicador com contagem e lista clicável que leva ao local.
- **Com Erro:** entra em pausa. O **Texto** fica sem sublinhados, o Diagrama congelado mantém suas marcas e o indicador mostra "em pausa".
- **Schema ausente, com Erro ou inválido:** o indicador mostra o problema e leva ao schema, e o Documento fica sem marcas.
- Pode ser desligada por Documento. O perfil lembra disso e mantém a associação.

## Gerar schema

- Draft 2020-12, com tipos inferidos, em uma aba nova não salva.
- Em objetos, as chaves presentes vão em `required`.
- Itens de array são fundidos em um só schema, com a união das chaves; `required` só leva as presentes em todos os itens. Tipos diferentes viram uma lista de tipos.
- Sem `examples`, `enum` nem formatos.

## Resolver `$ref`

- O resultado abre em uma aba nova não salva. Recursões ficam como `$ref`.
- Se passar de 50 MB, a ação para com aviso e nada é aberto. Entre 5 e 50 MB, valem os [limites de tamanho](./documento.md#limites-de-tamanho).

## Crate

`jsonschema` com `default-features = false`, sem cliente HTTP, com versão fixada e carregador próprio para arquivos locais e abas.

## Histórico

Tickets: [escopo do JSON Schema](https://github.com/edalcin/openJSONeditor/issues/16), [desempenho e testes](https://github.com/edalcin/openJSONeditor/issues/25).
