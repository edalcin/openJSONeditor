---
type: Roadmap
title: Próximos passos
description: Estado atual do openJSONeditor e como continuar o trabalho na próxima sessão.
---

# Próximos passos

Atualizado em 2026-12-23, ao fim da sessão que criou as abas, a instância única e os recentes.

## Onde estamos

Marco 1 em implementação. Já existe:

- o workspace com as crates `core` (`crates/core`) e `app` (`crates/app`), com Rust, gpui e GPUI Kit em versões fixas;
- a janela com abas, cada uma com um Documento, que abre com `{}` e segue o tema e o idioma do Windows;
- abrir, salvar e "Salvar como", com codificações, gravação segura e limites de tamanho (`arquivo` na `core`), pelo menu, por atalho, por arrastar e soltar ou com caminhos na linha de comando;
- a instância única (`instancia` na `core`): a segunda execução entrega os caminhos à primeira;
- os 10 recentes, a última pasta e o arquivo de preferências (`perfil` na `core`), que por enquanto só tem `pastaPadrao`;
- a análise do Texto na `core` (`analise`), com posições, Erros e Avisos, que roda em segundo plano e aparece na barra de estado;
- a projeção e o layout na `core` (`conteudo`, `projecao` e `layout`), e o Diagrama ao lado do Texto, com zoom, Lotes, Recolher e congelamento com Erro;
- a Seleção (`selecao` na `core`), sincronizada com o Texto, com navegação por setas e `Shift+clique`. O cursor do Texto leva a vista ao Nó;
- as regras de edição na `core` (`edicao`): trocar valor, renomear, inserir, mover e apagar por troca de um trecho, no estilo dos vizinhos. Na interface, só trocar um valor simples, por duplo clique ou `Enter` no Diagrama;
- o download por WinHTTP na `core`, com progresso e cancelamento, ainda sem uso pela interface;
- o instalador `.msi` por usuário (`instalador/`), com "Abrir com" para `.json`, ainda sem atualização pelo aplicativo nem publicação por tag, que ficam em [Instalador, atualização e Sobre](https://github.com/edalcin/openJSONeditor/issues/42);
- a CI com build, testes, `clippy`, `cargo-deny` e o `.msi` como artefato de cada push, e o Dependabot.

- **O que construir:** a [Especificação da v1](./especificacao/index.md), única fonte vigente das decisões de produto.
- **Como construir:** a [Arquitetura da v1](./arquitetura.md) e as [Decisões de arquitetura](./adr/index.md).
- **Em que ordem:** 22 issues, uma por fatia, nos [milestones](https://github.com/edalcin/openJSONeditor/milestones) do marco 1 (Núcleo, `0.1.0`) e do marco 2 (Paridade, `1.0.0`), com bloqueios nativos do GitHub.

## Retomar aqui

Implementar uma issue por sessão. A próxima é a dos [Rascunhos](https://github.com/edalcin/openJSONeditor/issues/34), que começa por decidir com o usuário o que vale para arquivos de centenas de MB. As [Configurações](https://github.com/edalcin/openJSONeditor/issues/39), pedidas pelo usuário, dependem dela.

Para listar as que estão livres, em ordem:

```sh
gh issue list --state open --limit 100 --json number,title,milestone,assignees,blockedBy --jq 'sort_by(.number)[] | select(.milestone and (.assignees | length) == 0 and ([.blockedBy.nodes[] | select(.state == "OPEN")] | length) == 0) | "#\(.number) \(.title)"'
```

Em cada sessão:

1. Atribuir a issue a si e ler as seções da especificação que ela cita.
2. Implementar e conferir os critérios de aceite, conforme [Qualidade e aceite](./especificacao/qualidade-e-aceite.md#quando-uma-fatia-está-pronta).
3. Fechar a issue e atualizar este documento.

O usuário instala o `.msi` de cada fatia, testa quando quiser, e o retorno dele vira ajuste ou issue. O aceite formal continua no fim de cada marco. O marco 2 começa depois do aceite do marco 1.

## Provisório

- Fechar a janela pergunta por cada Documento alterado, e as abas não voltam ao reabrir. Com os [Rascunhos](https://github.com/edalcin/openJSONeditor/issues/34), vale a especificação.
- Arrastar e soltar arquivos na janela não foi conferido em execução, porque exigiria tomar o mouse do usuário. A issue das [abas](https://github.com/edalcin/openJSONeditor/issues/33) só fecha depois disso.
- Salvar ainda não confere se outro programa mudou o arquivo, o que também faz parte dos Rascunhos.
- Reiniciar o Windows ou sair da sessão fecha o aplicativo sem perguntar e perde as alterações não salvas: o gpui aceita sempre o encerramento. Os Rascunhos resolvem.
- `Enter` insere sempre LF, mesmo em arquivo com CRLF, porque o editor do GPUI Kit o fixa. A especificação pede o estilo vizinho.
- A vista sempre segue o cursor do Texto. A preferência que desliga isso vem com as Configurações.

## Riscos a comprovar cedo

- **Fluidez em computador comum:** só o usuário a avalia, com o aplicativo instalado. O agente não faz testes de desempenho: ajusta a partir do retorno dele. Se falhar, a escolha da biblioteca de interface volta à discussão.
- **Leitor de tela:** testado só pela UI Automation, que encontra o item selecionado no Diagrama com nome e estado. A fala do Narrator e do NVDA não foi testada.

## Pesquisas

Cada relatório fica em um branch próprio, que não é mesclado.

- [Comportamento do ToDiagram](https://github.com/edalcin/openJSONeditor/blob/research/comportamento-todiagram/docs/pesquisa/comportamento-todiagram.md)
- [Edição de JSON sem perda](https://github.com/edalcin/openJSONeditor/blob/research/edicao-json-sem-perda/docs/pesquisa/edicao-json-sem-perda.md)
- [JSON Schema em Rust](https://github.com/edalcin/openJSONeditor/blob/research/json-schema-rust/docs/pesquisa/json-schema-rust.md)
- [Bibliotecas de interface](https://github.com/edalcin/openJSONeditor/blob/research/bibliotecas-interface-rust/docs/pesquisa/bibliotecas-interface-rust.md)
- [Layout do diagrama](https://github.com/edalcin/openJSONeditor/blob/research/layout-diagrama/docs/pesquisa/layout-diagrama.md)

O protótipo do layout está no branch descartável [`prototype/layout-diagrama`](https://github.com/edalcin/openJSONeditor/tree/prototype/layout-diagrama/prototipos/layout-diagrama).

## Cuidados com o ambiente

- O repositório fica em um drive de rede (`S:`), onde subagentes com `isolation: "worktree"` falham. Para trabalho paralelo, usar um clone por agente em disco local.
- Compilar com `CARGO_TARGET_DIR` em disco local: em `S:` é lento.
- Atualizar o GPUI Kit exige mudar juntas as quatro versões `gpui-*` de `crates/app/Cargo.toml`. O Dependabot as ignora de propósito.
- O gpui chama o observador de aparência uma vez ao abrir a janela. Um tema escolhido pelo usuário precisa ser respeitado nele, ou volta ao do Windows.
- Para testar sem tocar nos dados nem na janela aberta do usuário, trocar `APPDATA` e `LOCALAPPDATA` do processo: a instância única é por pasta de dados locais. Assim, vários cenários rodam em paralelo.
- O GPUI Kit só embute 101 ícones. Um `IconName` fora de `default-icons.txt` compila, mas não aparece.
- O aplicativo pode ser conferido sem tirar o foco do usuário: `PostMessage` para digitar, UI Automation para ler e clicar, `PrintWindow` para capturar.
- Um `Change` do editor de Texto não acontece no valor inicial: a primeira análise é pedida ao criar o Documento.
- Para conferir atalhos com `Ctrl` sem tirar o foco do usuário: `AttachThreadInput` e `SetKeyboardState`, mantidos até a mensagem ser processada.
- O instalador precisa ser conferido como o usuário o usa, por `Invoke-Item`, além do modo silencioso.
- Capturas de teste nunca entram no repositório. A exceção são as imagens do README, abaixo.
- Ao testar um `.msi`, desinstalar no fim todo produto de teste e comparar o executável instalado com o gerado: um produto esquecido já impediu a atualização do aplicativo.
- As imagens do [README](../README.md) ficam em `docs/imagens/`, em tema claro e escuro. Refazê-las quando a interface mudar de forma visível.
