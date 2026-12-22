---
type: ADR
title: Núcleo síncrono e sem interface
description: Por que o código se divide em duas crates e por que a que não desenha nada só tem funções síncronas.
tags: [adr, arquitetura, rust]
---

# Núcleo síncrono e sem interface

O workspace tem duas crates: `core`, com tudo o que não é interface, inclusive disco, rede e API do Windows, e `app`, com a interface em GPUI Kit. A `core` não depende de gpui e só oferece funções síncronas; a `app` as roda no executor do gpui e descarta resultados de revisões antigas do **Texto**. Assim, a gravação segura e os **Rascunhos**, que podem causar perda de dados, são testados sem compilar a interface, e trocar a biblioteca de interface não alcança a `core`.

## Considered Options

- **Uma crate só:** a separação seria convenção, e todo teste compilaria o gpui.
- **Uma crate por assunto:** mais fronteiras para manter, sem ganho, porque nada será publicado como biblioteca.
- **Terceira crate para disco, rede e Windows:** facilitaria outros sistemas, que estão fora da v1. Os módulos já ficam isolados, então a separação pode ser feita depois.
- **Threads próprias com canais ou tokio:** acrescentam protocolo ou dependências para um trabalho que é quase todo cálculo.

## Consequences

- Soltar uma tarefa do gpui não interrompe um cálculo síncrono. Por isso há no máximo uma análise por **Documento**, e as funções demoradas recebem um sinal de cancelamento.
- O layout mede os **Nós** por contagem de colunas, sem consultar o sistema de texto do gpui.

Visão completa em [Arquitetura da v1](../arquitetura.md).
