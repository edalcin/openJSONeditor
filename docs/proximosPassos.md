---
type: Roadmap
title: Próximos passos
description: Estado atual do openJSONeditor e como continuar o trabalho na próxima sessão.
---

# Próximos passos

Atualizado em 2026-12-27. O usuário aceitou o marco 1 na versão `0.1.9` e o marco 2 na `1.0.0`, publicada nesse dia. A v1 está completa.

## Onde estamos

Os dois marcos da v1 estão prontos e aceitos. Já existe:

- o workspace com as crates `core` (`crates/core`) e `app` (`crates/app`), com Rust, gpui e GPUI Kit em versões fixas;
- a janela com abas, cada uma com um Documento, que abre com `{}`;
- as Configurações (`janela/configuracoes.rs` na `app`), com tema, idioma, pasta padrão, preferências de edição e dados locais. As preferências em uso ficam em um só lugar (`preferencias.rs` na `app`), e uma nova entra na tabela `CAMPOS` da `core`;
- abrir, salvar e "Salvar como", com codificações, gravação segura e limites de tamanho (`arquivo` na `core`), pelo menu, por atalho, por arrastar e soltar ou com caminhos na linha de comando;
- o aviso ao abrir um arquivo JSON Lines, reconhecido pelo conteúdo (`e_json_lines` em `analise` na `core`, `janela/arquivos.rs` na `app`). O suporte ao formato é a [52](https://github.com/edalcin/openJSONeditor/issues/52), fora dos marcos;
- a correção de um Erro pelo botão da barra de estado ou por `Ctrl+.`. A análise devolve o conserto junto do Erro (`Correcao` em `analise`), e só quando ele é um só. A vírgula do `Enter` usa o mesmo conserto (`falta_virgula` em `digitacao`);
- a instância única (`instancia` na `core`): a segunda execução entrega os caminhos à primeira;
- os 10 recentes, a última pasta e o arquivo de preferências (`perfil` na `core`), que pode ser editado à mão, com Avisos no que não vale;
- a sessão, os Rascunhos e o log (`perfil` na `core`): fechar não pergunta nada, e as abas voltam com as alterações e a vista do Diagrama, também após falha ou reinício do Windows;
- a reação a mudanças feitas por outros programas: recarga sozinha ou faixa, pergunta antes de salvar por cima e arquivo apagado;
- a análise do Texto na `core` (`analise`), com posições, Erros e Avisos, que roda em segundo plano e aparece na barra de estado;
- a projeção e o layout na `core` (`conteudo`, `projecao` e `layout`), e o Diagrama ao lado do Texto, com zoom, Lotes, Recolher e congelamento com Erro;
- a Seleção (`selecao` na `core`), sincronizada com o Texto, com navegação por setas e `Shift+clique`. O cursor do Texto leva a vista ao Nó;
- as regras de edição na `core` (`edicao`): trocar valor, renomear, inserir, mover e apagar por troca de um trecho, no estilo dos vizinhos. Na interface (`visoes/edicao.rs` e `visoes/acoes.rs` na `app`), editar chaves e valores simples no lugar, trocar o tipo, inserir, mover, copiar e apagar, com a barra junto à Seleção, o menu do botão direito e os avisos com "Desfazer". O `historico` da `core` reconhece um desfazer ou refazer de uma ação do Diagrama, para a Seleção e o Recolher seguirem o mesmo item;
- o `Enter` do Texto: onde a linha vizinha termina em CRLF, `Documento::quebrar_linha` o faz no lugar do editor do GPUI Kit, que só insere LF. As regras de recuo são as dele, em `digitacao` na `core`;
- a busca: a do Texto usa a procura do GPUI Kit com uma barra própria (`janela/busca_do_texto.rs` na `app`), porque a dele tem controles sem nome. A do Diagrama procura por trecho ou caminho em segundo plano (`busca` na `core`), com o painel, a lista e os destaques (`visoes/busca.rs` e `visoes/desenho.rs` na `app`). `Visoes::coberto` diz quanto do alto de cada Visão o painel esconde;
- ocultar Campos pelo nome da chave: `Dobras` guarda as chaves ocultas, a `projecao` põe a linha "N Campos ocultos" no Nó, e `Alvo::posicao` leva um Campo oculto a essa linha. O painel e o botão estão em `visoes/campos.rs` na `app`, a listagem, em `chaves` na `core`, e a lista por arquivo, em `perfil/por_arquivo.rs`. Em um Documento sem arquivo, ela fica na sessão;
- as Visões (`visoes.rs` na `app`): uma só entidade, `Visoes`, tem a Seleção, a edição, o menu e a busca, e cada Visão é uma superfície (`visoes/diagrama.rs`, `visoes/arvore.rs` e `visoes/tabela.rs`). `Visoes::em_uso` é a Visão das ações, a última com foco. As linhas da Árvore e da Tabela estão em `arvore` e `tabela` na `core`. Uma célula sem chave não é um item do Documento: a Seleção é o objeto dela, e a coluna fica em `VisaoEmTabela::ausente`. O arranjo por arquivo fica em `perfil/por_arquivo.rs`, que serve a qualquer coisa lembrada por arquivo (`Lembrado`);
- a exportação em SVG e PNG (`exportacao` na `core`, `janela/exportacao.rs` na `app`), com salvar, copiar, andamento e cancelamento. O que mudar no desenho do Diagrama (`visoes/desenho.rs`) precisa mudar também em `exportacao/svg.rs`;
- a validação com JSON Schema: `esquema` na `core` lê o schema com todos os `$ref` antes de compilar, sem rede, e devolve as Violações por item. Na `app`, cada aba tem uma `Validacao` (`validacao.rs`), que decide o schema, quando recarregá-lo e quando validar. O resultado fica no `Documento`, de onde o Texto, as Visões e a lista (`violacoes.rs`) o leem. O texto de uma regra nova entra em `explicar`, em `violacoes.rs`. A barra de estado tem o indicador e o menu do schema;
- gerar um schema e resolver os `$ref` (`esquema/gerar.rs` e `esquema/resolver.rs` na `core`): os dois escrevem um texto novo por `Escrita`, que para nos limites. Na `app`, `Validacao::criar` os roda em segundo plano, e a janela abre o resultado com `Aba::criada`;
- o foco por teclado (`janela/foco.rs` na `app`), com as áreas do `F6`, e o contorno da área em foco (`contorno.rs`);
- a lista de atalhos (`janela/atalhos.rs` na `app`), aberta por `F1`. Um atalho novo entra nela, na [especificação](./especificacao/acessibilidade-e-atalhos.md#atalhos) e no README;
- a atualização pelo aplicativo, na seção Sistema das Configurações (`atualizacao` na `core`, `janela/atualizacao.rs` na `app`): procura, baixa, confere o SHA-256, fecha guardando tudo e reabre na versão nova;
- o Sobre (`janela/sobre.rs` na `app`), com as licenças de terceiros que a CI gera com o `cargo-about` (`about.toml` e `licencas.hbs`);
- o instalador `.msi` por usuário (`instalador/`), com "Abrir com" para `.json`, publicado em um Release por tag `vX.Y.Z`.
- a CI com build, testes, `clippy`, `cargo-deny` e o `.msi` como artefato de cada push, e o Dependabot.

- **O que construir:** a [Especificação da v1](./especificacao/index.md), única fonte vigente das decisões de produto.
- **Como construir:** a [Arquitetura da v1](./arquitetura.md) e as [Decisões de arquitetura](./adr/index.md).
- **Como foi feito:** 22 issues, uma por fatia, nos [milestones](https://github.com/edalcin/openJSONeditor/milestones) do marco 1 (Núcleo, `0.x`) e do marco 2 (Paridade, `1.0.0`), com bloqueios nativos do GitHub.

## Retomar aqui

Não há trabalho pendente da v1. O que vier do uso da `1.0.0` vira issue e tem prioridade.

A única issue aberta é a [52](https://github.com/edalcin/openJSONeditor/issues/52), suporte a JSON Lines, uma possibilidade para a próxima versão. Ela está fora dos marcos e não tem especificação: antes de implementar, é preciso definir o comportamento com o usuário.

Antes de qualquer mudança no código, ver o limite do executável em [Provisório](#provisório): a folga é de cerca de 26 KB.

Para listar as issues livres de um marco, em ordem:

```sh
gh issue list --state open --limit 100 --json number,title,milestone,assignees,blockedBy --jq 'sort_by(.number)[] | select(.milestone and (.assignees | length) == 0 and ([.blockedBy.nodes[] | select(.state == "OPEN")] | length) == 0) | "#\(.number) \(.title)"'
```

Em cada sessão:

1. Atribuir a issue a si e ler as seções da especificação que ela cita.
2. Implementar e conferir os critérios de aceite, conforme [Qualidade e aceite](./especificacao/qualidade-e-aceite.md#quando-uma-fatia-está-pronta).
3. Fechar a issue e atualizar este documento.

Cada mudança pronta sai em uma versão de correção (`1.0.1`, `1.0.2`…), que o usuário instala por "Procurar atualizações". Ele testa quando quiser, e o retorno dele vira ajuste ou issue. O aceite formal fica para o fim de um marco, se houver outro.

## Provisório

- Com a restauração desligada, reiniciar o Windows ainda fecha o aplicativo sem perguntar e perde as alterações não salvas: o gpui aceita sempre o encerramento.
- Ao iniciar, os arquivos novos só abrem depois das abas da última sessão. Se uma delas está em uma pasta de rede desconectada, a espera é a do Windows.

- Um schema feito para isso, com `$ref` que se multiplicam, pode ocupar um núcleo por muito tempo: o validador só vê o cancelamento entre uma Violação e outra. A janela não trava, mas aquele Documento fica em "Validando…", e desligar a validação não interrompe a que já começou.
- O executável da CI ficou a cerca de 26 KB do limite de 35 MB na `1.0.0`: quase qualquer código novo passa dele e reprova a CI. Antes da próxima mudança, é preciso reduzi-lo ou reabrir a [discussão](./especificacao/distribuicao.md#limite-de-tamanho).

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
- O gpui só põe a barra de título no tema do Windows, e o faz logo depois de avisar que ele mudou. Com um tema escolhido, `barra_de_titulo` na `core` a corrige em seguida.
- Para publicar: mudar `version` no `Cargo.toml` da raiz, commitar com o `Cargo.lock` e enviar a tag `v<versão>`. O Release tem um só `.msi`, que é o que o aplicativo baixa. Em seguida, subir a versão de correção no `main`: um build `-dev` é anterior à versão de mesmo número.
- Para conferir o executável de um `.msi` sem instalar nem tocar no do usuário: `msiexec /a <msi> /qn TARGETDIR=<pasta>` só extrai os arquivos.
- Para testar a atualização: um build de desenvolvimento aceita outra origem em `OPENJSONEDITOR_RELEASES` (`http://127.0.0.1:<porta>`, com `/latest` no formato da API do GitHub). Usar uma cópia do `.wxs` com outro nome, pasta, `UpgradeCode` e `Guid`, para não tocar no aplicativo do usuário. O aplicativo aberto pelo instalador não herda as variáveis do teste.
- Sem `LICENCAS_DE_TERCEIROS`, com o caminho do arquivo gerado, um build local traz só um aviso no lugar das licenças. O de uma tag falha.
- Em `Role::Label`, o leitor de tela lê `aria_value`, não `aria_label`.
- O diálogo do GPUI Kit trata `Enter` antes do botão em foco. `janela::instalar_teclas` anula essa tecla.
- Trocar o tema do GPUI Kit volta aos tamanhos de letra dele: o do Texto é reaplicado depois.
- Para testar sem tocar nos dados nem na janela aberta do usuário, trocar `APPDATA` e `LOCALAPPDATA` do processo: a instância única é por pasta de dados locais. Assim, vários cenários rodam em paralelo.
- O editor do GPUI Kit apaga os sublinhados (`DiagnosticSet`) a cada mudança do Texto: `Documento::sublinhar` os repõe. Ele lê a dica como Markdown.
- Um cenário de teste que falha deixa o aplicativo aberto, e o executável fica travado: o build falha com "Acesso negado", e os testes seguintes usam o anterior.
- O GPUI Kit só embute 101 ícones. Um `IconName` fora de `default-icons.txt` compila, mas não aparece.
- O aplicativo pode ser conferido sem tirar o foco do usuário: `PostMessage` para digitar, UI Automation para ler e clicar, `PrintWindow` para capturar.
- O gpui só avisa a perda de foco em janela ativa. Para conferir o clique fora de uma edição, enviar antes `WM_NCACTIVATE` e `WM_ACTIVATE` à janela, o que não tira o foco do usuário.
- O que recebe digitação sobre o Diagrama fica fora do `div` com o contexto de teclas dele, como o painel da busca. Dentro, `Espaço` e outras teclas acionariam o Diagrama.
- Um botão sobre o Diagrama fica em um elemento com o contexto `BOTOES` (`visoes.rs`). Sem ele, `Enter` e `Espaço` acionariam o Diagrama, não o botão.
- Um menu aberto sobre o Diagrama herda as teclas dele. Uma tecla nova do Diagrama entra também em `caladas` (`visoes.rs`), para não agir por trás do menu.
- O `uniform_list` do gpui arredonda a altura da linha conforme a escala do Windows. Para saber onde uma linha está, usar a altura que ele mediu (`altura_da_linha` em `visoes/arvore.rs` e `visoes/tabela.rs`), não a pedida.
- O GPUI Kit não permite dar nome ao grupo das abas. As abas têm.
- Uma ação nova do Diagrama entra em `abrir_menu` (`visoes/acoes.rs`) e, se for das mais usadas, em `barra`. As duas já tratam o bloqueio por Erro.
- Um `Change` do editor de Texto não acontece no valor inicial: a primeira análise é pedida ao criar o Documento.
- Para conferir atalhos com `Ctrl` sem tirar o foco do usuário: `AttachThreadInput` e `SetKeyboardState`, mantidos até a mensagem ser processada.
- O Documento anuncia o Diagrama novo (`DiagramaTrocado`) antes de mudar o destaque da Seleção, que notifica o editor de Texto. Na ordem inversa, quem observa os dois procuraria no Diagrama anterior um item do novo, o que já derrubou o aplicativo.
- O fim da sessão do Windows pode ser simulado com `WM_ENDSESSION` para as janelas do processo, inclusive as só de mensagens.
- O `Alt+clique` do GPUI Kit no fim de uma linha com CRLF deixa o cursor entre o CR e o LF. O `Enter` já trata isso; digitar ali ainda separa os dois.
- O instalador precisa ser conferido como o usuário o usa, por `Invoke-Item`, além do modo silencioso.
- O "Salvar" do Windows, aberto por `dialogo::escolher_destino`, não aparece bem na UI Automation: conferir com `EnumChildWindows`, `WM_SETTEXT` e `WM_COMMAND`.
- Em testes de teclado em paralelo, as janelas disputam a ativação e a UI Automation pode não informar o foco. Repetir sozinho o cenário que falhar.
- Capturas de teste nunca entram no repositório. A exceção são as imagens do README, abaixo.
- Ao testar um `.msi`, desinstalar no fim todo produto de teste e comparar o executável instalado com o gerado: um produto esquecido já impediu a atualização do aplicativo.
- As imagens do [README](../README.md) ficam em `docs/imagens/`, em tema claro e escuro. Refazê-las quando a interface mudar de forma visível.
