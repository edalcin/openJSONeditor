---
type: Roadmap
title: Próximos passos
description: Estado atual do openJSONeditor e como continuar o trabalho na próxima sessão.
---

# Próximos passos

Atualizado em 2026-12-20, ao fim da sessão que definiu os arquivos aceitos.

## Onde estamos

Fase de planejamento. Ainda não há código. O [mapa da especificação da v1](https://github.com/edalcin/openJSONeditor/issues/1) guarda o destino, as decisões tomadas, o que falta definir e o que está fora do escopo. Os 16 tickets são sub-issues do mapa, com bloqueios nativos do GitHub.

Já decidido pelo usuário:

- **Escopo da v1:** paridade local com o ToDiagram para JSON, em dois marcos (ver "Depois do mapa").
- **Tecnologia:** Rust nativo puro, sem HTML, JavaScript ou WebView. Windows primeiro. A biblioteca de interface ainda não foi escolhida.
- **Acompanhamento:** GitHub Issues.
- **Arquivos aceitos:** comentários e vírgulas finais com aviso, sem perda ao editar; fluidez garantida até 5 MB ou 50 mil nós e teto de 50 MB. Detalhes em [Definir quais arquivos JSON o editor aceita](https://github.com/edalcin/openJSONeditor/issues/7).

## Retomar aqui

1. Conferir as pesquisas de [bibliotecas de interface](https://github.com/edalcin/openJSONeditor/issues/3) e de [layout](https://github.com/edalcin/openJSONeditor/issues/5), que estavam sendo encerradas quando a sessão terminou:
   - **issue fechada:** confirmar que há uma linha para ela em "Decisions so far" no mapa; se não houver, acrescentar;
   - **issue aberta:** ler o comentário, se houver, e completar a pesquisa no branch `research/<nome>`. Ela está atribuída ao usuário desde a sessão anterior, por isso não aparece na fronteira.
2. Depois, um ticket por sessão, com `/wayfinder https://github.com/edalcin/openJSONeditor/issues/1`.

Sem bloqueio: [ciclo de vida dos arquivos e das abas](https://github.com/edalcin/openJSONeditor/issues/8), [nome, idioma e licença](https://github.com/edalcin/openJSONeditor/issues/9), [modelo do documento e sincronização](https://github.com/edalcin/openJSONeditor/issues/12), [como o JSON vira nós e campos](https://github.com/edalcin/openJSONeditor/issues/13) e [escopo do JSON Schema](https://github.com/edalcin/openJSONeditor/issues/16).

O mapa termina quando não restarem tickets nem itens em "Not yet specified".

## Pesquisas

Cada relatório fica em um branch próprio, que não é mesclado.

| Pesquisa | Situação em 2026-12-20 | Relatório |
|---|---|---|
| Comportamento do ToDiagram | concluída | [comportamento-todiagram.md](https://github.com/edalcin/openJSONeditor/blob/research/comportamento-todiagram/docs/pesquisa/comportamento-todiagram.md) |
| Edição de JSON sem perda | concluída | [edicao-json-sem-perda.md](https://github.com/edalcin/openJSONeditor/blob/research/edicao-json-sem-perda/docs/pesquisa/edicao-json-sem-perda.md) |
| JSON Schema em Rust | concluída | [json-schema-rust.md](https://github.com/edalcin/openJSONeditor/blob/research/json-schema-rust/docs/pesquisa/json-schema-rust.md) |
| Bibliotecas de interface | em encerramento | branch `research/bibliotecas-interface-rust` |
| Layout do diagrama | em encerramento | branch `research/layout-diagrama` |

## O que as pesquisas já mudaram

Fatos para levar às conversas. Ainda não são decisões.

- **O ToDiagram perde dados ao editar no diagrama.** Ele reescreve o texto inteiro: some com comentários e chaves duplicadas e altera números grandes. Alterar só o trecho editado é viável em Rust. Decidir em [modelo do documento e sincronização](https://github.com/edalcin/openJSONeditor/issues/12).
- **Parser:** nenhuma crate cobre tudo o que foi decidido sobre os arquivos aceitos; um parser próprio é viável.
- **O glossário precisa de ajuste.** `GLOSSARY.md` define Nó como um objeto, mas no ToDiagram todo item de array vira nó, inclusive valores simples. Acertar em [como o JSON vira nós e campos](https://github.com/edalcin/openJSONeditor/issues/13).
- **JSON Schema:** validar é simples; gerar dados de exemplo não tem crate madura.

## Cuidados com o ambiente

- O repositório fica em um drive de rede (`S:`), onde subagentes com `isolation: "worktree"` falham. Para trabalho paralelo, usar um clone por agente em disco local.
- Capturas de tela nunca entram no repositório.

## Depois do mapa

1. Marco 1, núcleo: texto e diagrama sincronizados, edição no diagrama, recolher, busca, abas, arquivos, tema claro/escuro e exportação PNG/SVG.
2. Marco 2, paridade: JSON Schema, ocultar campos, árvore, tabela e temas personalizados.
