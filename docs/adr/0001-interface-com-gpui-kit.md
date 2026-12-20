---
type: ADR
title: Interface com GPUI Kit
description: Por que a v1 usa GPUI Kit sobre gpui, apesar de ser a opção mais pesada e recente.
tags: [adr, interface, rust]
---

# Interface com GPUI Kit

A v1 usa **GPUI Kit** (sobre gpui) para toda a interface. Foi a única biblioteca avaliada com editor de código pronto que se manteve fluida com 5 MB de Texto ao lado de um Diagrama de 50 mil Nós. Aceitamos em troca uma dependência grande, recente e com API ainda instável no gpui.

## Considered Options

- **Freya:** refaz as cores do documento inteiro a cada tecla, cerca de 460 ms com 4,6 MB. Corrigir exigiria reescrever o editor dela.
- **egui com editor de texto próprio:** mais leve e madura, mas o editor seria um projeto à parte. Continua como plano B.
- **iced e Slint:** descartadas antes do protótipo, por não terem editor adequado.

## Consequences

- As versões de gpui e GPUI Kit ficam fixadas; cada atualização é uma tarefa própria.
- Zoom, descarte do que está fora da tela e índice espacial do Diagrama são código nosso.
- A dobra de código no Texto fica desligada em arquivos grandes, porque estoura o quadro com 5 MB.
- A fluidez não foi medida em um computador comum. Se a versão instalada falhar nisso, esta decisão volta à discussão.

Medições em [Provar editor de texto e canvas nas bibliotecas candidatas](https://github.com/edalcin/openJSONeditor/issues/11).
