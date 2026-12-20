---
type: Roadmap
title: Próximos passos
description: Estado atual do openJSONeditor e como continuar o trabalho na próxima sessão.
---

# Próximos passos

Atualizado em 2026-12-20, ao fim da sessão que escolheu as bibliotecas de interface candidatas.

## Onde estamos

Fase de planejamento. Ainda não há código. O [mapa da especificação da v1](https://github.com/edalcin/openJSONeditor/issues/1) guarda o destino, as decisões tomadas, o que falta definir e o que está fora do escopo. Os 16 tickets são sub-issues do mapa, com bloqueios nativos do GitHub.

Já decidido pelo usuário:

- **Escopo da v1:** paridade local com o ToDiagram para JSON, em dois marcos (ver "Depois do mapa").
- **Tecnologia:** Rust nativo puro, sem HTML, JavaScript ou WebView. Windows primeiro. A biblioteca de interface sairá dos protótipos.
- **Acompanhamento:** GitHub Issues.
- **Arquivos aceitos:** comentários e vírgulas finais com aviso, sem perda ao editar; fluidez garantida até 5 MB ou 50 mil nós e teto de 50 MB. Detalhes em [Definir quais arquivos JSON o editor aceita](https://github.com/edalcin/openJSONeditor/issues/7).
- **Ciclo de vida:** janela única com abas, gravação segura por ação explícita e restauração completa ao reabrir. Detalhes em [Definir o ciclo de vida dos arquivos e das abas](https://github.com/edalcin/openJSONeditor/issues/8).
- **Editor de texto:** preferir uma biblioteca com editor de código pronto que cumpra a meta de fluidez. Escrever um editor próprio é o plano B, só se as opções prontas reprovarem no protótipo.
- **Leitor de tela:** desejável. O protótipo verifica o suporte, que serve de desempate, mas a falha não elimina uma biblioteca.
- **Tamanho:** executável final da v1 até 30 MB. O número de crates é acompanhado, sem teto. Passar do limite reabre a discussão.
- **Bibliotecas candidatas:** GPUI Kit e Freya recebem protótipo. O egui, com editor próprio, só entra se as duas reprovarem. Uma lista curta de falhas elimina; o restante só desempata, e o usuário escolhe entre as aprovadas. A fluidez é julgada em um notebook comum com vídeo integrado. Detalhes em [Escolher as bibliotecas de interface candidatas](https://github.com/edalcin/openJSONeditor/issues/10).

## Retomar aqui

Executar um ticket por sessão, com `/wayfinder https://github.com/edalcin/openJSONeditor/issues/1`. O melhor próximo é [provar editor de texto e canvas nas bibliotecas candidatas](https://github.com/edalcin/openJSONeditor/issues/11), que define a biblioteca da v1. Antes da medição final, o usuário precisa providenciar um notebook comum com vídeo integrado e Windows.

Também sem bloqueio: [nome, idioma e licença](https://github.com/edalcin/openJSONeditor/issues/9), [modelo do documento e sincronização](https://github.com/edalcin/openJSONeditor/issues/12), [como o JSON vira nós e campos](https://github.com/edalcin/openJSONeditor/issues/13) e [escopo do JSON Schema](https://github.com/edalcin/openJSONeditor/issues/16).

O mapa termina quando não restarem tickets nem itens em "Not yet specified".

## Pesquisas

Cada relatório fica em um branch próprio, que não é mesclado.

| Pesquisa | Situação em 2026-12-20 | Relatório |
|---|---|---|
| Comportamento do ToDiagram | concluída | [comportamento-todiagram.md](https://github.com/edalcin/openJSONeditor/blob/research/comportamento-todiagram/docs/pesquisa/comportamento-todiagram.md) |
| Edição de JSON sem perda | concluída | [edicao-json-sem-perda.md](https://github.com/edalcin/openJSONeditor/blob/research/edicao-json-sem-perda/docs/pesquisa/edicao-json-sem-perda.md) |
| JSON Schema em Rust | concluída | [json-schema-rust.md](https://github.com/edalcin/openJSONeditor/blob/research/json-schema-rust/docs/pesquisa/json-schema-rust.md) |
| Bibliotecas de interface | concluída | [bibliotecas-interface-rust.md](https://github.com/edalcin/openJSONeditor/blob/research/bibliotecas-interface-rust/docs/pesquisa/bibliotecas-interface-rust.md) |
| Layout do diagrama | concluída | [layout-diagrama.md](https://github.com/edalcin/openJSONeditor/blob/research/layout-diagrama/docs/pesquisa/layout-diagrama.md) |

## O que as pesquisas já mudaram

Fatos para levar às conversas. Ainda não são decisões.

- **O ToDiagram perde dados ao editar no diagrama.** Ele reescreve o texto inteiro: some com comentários e chaves duplicadas e altera números grandes. Alterar só o trecho editado é viável em Rust. Decidir em [modelo do documento e sincronização](https://github.com/edalcin/openJSONeditor/issues/12).
- **Parser:** nenhuma crate cobre tudo o que foi decidido sobre os arquivos aceitos; um parser próprio é viável.
- **O glossário precisa de ajuste.** `GLOSSARY.md` define Nó como um objeto, mas no ToDiagram todo item de array vira nó, inclusive valores simples. Acertar em [como o JSON vira nós e campos](https://github.com/edalcin/openJSONeditor/issues/13).
- **Interface:** o editor de texto com 5 MB é o que mais separa as bibliotecas.
- **Layout:** calcular posições não é o gargalo. Arrays muito longos geram diagramas de milhões de pixels de altura e pedem tratamento próprio.
- **JSON Schema:** validar é simples; gerar dados de exemplo não tem crate madura.

## Cuidados com o ambiente

- O repositório fica em um drive de rede (`S:`), onde subagentes com `isolation: "worktree"` falham. Para trabalho paralelo, usar um clone por agente em disco local.
- Capturas de tela nunca entram no repositório.

## Depois do mapa

1. Marco 1, núcleo: texto e diagrama sincronizados, edição no diagrama, recolher, busca, abas, arquivos, tema claro/escuro e exportação PNG/SVG.
2. Marco 2, paridade: JSON Schema, ocultar campos, árvore, tabela e temas personalizados.
