---
type: Overview
title: openJSONeditor
description: Apresentação do editor gráfico de arquivos JSON para Windows, com o que está decidido para a primeira versão.
tags: [json, editor, windows, rust]
---

# openJSONeditor

Editor gráfico interativo de arquivos JSON para Windows. Mostra o mesmo documento como texto e como diagrama, lado a lado, e permite editar nos dois.

> **Em planejamento.** Ainda não há código nem versão para baixar. Este documento descreve o que está decidido para a primeira versão.

## Como vai funcionar

- **Texto e diagrama sincronizados:** editar um atualiza o outro.
- **Sem perda de dados:** a edição preserva comentários, chaves duplicadas, números como foram escritos e fins de linha.
- **Arquivos grandes:** uso fluido até 5 MB ou 50 mil nós. Acima disso, até 50 MB, abre só o texto.
- **Várias abas em uma janela:** abas e alterações não salvas voltam ao reabrir o aplicativo.
- **Local e autônomo:** sem conta nem nuvem.

A interface será toda em Rust nativo, com [GPUI Kit](docs/adr/0001-interface-com-gpui-kit.md), sem HTML, JavaScript ou WebView. A experiência de referência é a do [editor do ToDiagram](https://todiagram.com/editor), sem usar código, marca ou recursos gráficos dele.

## Roteiro da primeira versão

1. **Núcleo:** texto e diagrama sincronizados, edição no diagrama, recolher ramos, busca, abas, abrir e salvar arquivos, tema claro/escuro e exportação PNG/SVG.
2. **Paridade:** JSON Schema, ocultar campos, visões em árvore e em tabela e temas personalizados.

Outros formatos, recursos de nuvem, Linux e macOS estão fora da primeira versão.

## Acompanhar o projeto

- [Próximos passos](docs/proximosPassos.md): estado atual e o que falta.
- [Mapa da especificação](https://github.com/edalcin/openJSONeditor/issues/1): decisões tomadas e em aberto.
- [Glossário](GLOSSARY.md): termos usados no projeto.
- [Índice da documentação](docs/index.md).

## Licença

Ainda não definida. A escolha é acompanhada em [Definir nome, idioma da interface e licença](https://github.com/edalcin/openJSONeditor/issues/9).
