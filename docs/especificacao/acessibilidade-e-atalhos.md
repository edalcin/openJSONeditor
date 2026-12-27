---
type: Specification
title: Acessibilidade e atalhos
description: O que o leitor de tela lê, foco por teclado, contraste e a lista completa de atalhos.
tags: [especificacao, marco-1, acessibilidade, atalhos]
---

# Acessibilidade e atalhos

## Leitor de tela

- Todo controle tem nome, no idioma da interface. **Avisos** e **Erros** também são anunciados.
- O **Texto** é lido. Limitação do GPUI Kit: acima de 1 MB, o leitor recebe só um trecho de até 4 KB em volta do cursor.
- No **Diagrama**, só o item selecionado é anunciado ao navegar por setas: chave, valor, tipo e posição. O Diagrama inteiro não é exposto como árvore.
- A **Árvore** é exposta como árvore, com nome, valor, tipo, nível e estado de cada linha à vista. A **Tabela** é exposta como tabela, com nome da coluna, valor e tipo de cada célula à vista, ou a falta da chave.
- Uma **Violação** é lida junto do item, na Seleção do Diagrama, na linha da Árvore e na célula ou linha da Tabela. O resultado da validação é anunciado.
- A v1 não declara conformidade com norma de acessibilidade. A conferência é feita pela UI Automation, não ouvindo o leitor de tela.

## Foco

- `F6` e `Shift+F6` percorrem em ciclo o menu, as abas, a faixa de arquivo alterado, o Texto, o Diagrama, a Árvore, a Tabela, a lista de **Violações** e a barra de estado, e outros painéis abertos. Uma área sem controles naquele momento é pulada.
- `Tab` indenta no Texto e, fora dele, passa pelos controles da área, sem sair dela.
- Com um menu aberto, `F6`, `Shift+F6` e `F10` o fecham. O foco volta ao último painel usado.
- Se o controle com foco some da tela, o foco vai ao último painel usado.
- A área e o controle com foco têm contorno. Diálogos prendem o foco e o devolvem ao fechar.

## Contraste e tamanho

- Temas de contraste do Windows não são tratados: o aplicativo segue com Claro ou Escuro.
- "Tamanho do texto" do Windows não é seguido. Nos menus e diálogos vale só a escala de tela.

## Atalhos

Fixos na v1. A lista aparece no aplicativo pelo item "Atalhos de teclado" do menu principal, logo antes de "Sobre", e por `F1`: um diálogo só de leitura, agrupado por área.

### Em toda a janela

| Ação | Atalho |
|---|---|
| Nova aba; abrir | `Ctrl+N`; `Ctrl+O` |
| Salvar; salvar como | `Ctrl+S`; `Ctrl+Shift+S` |
| Fechar aba | `Ctrl+W` |
| Próxima aba; anterior | `Ctrl+Tab`; `Ctrl+Shift+Tab` |
| Exportar imagem | `Ctrl+Shift+E` |
| Configurações | `Ctrl+,` |
| Próxima área; anterior | `F6`; `Shift+F6` |
| Menu principal | `F10` |
| Menu de contexto | `Shift+F10` ou tecla Menu |
| Atalhos de teclado | `F1` |

### No Texto e nas Visões, conforme o foco

| Ação | Atalho |
|---|---|
| Desfazer; refazer | `Ctrl+Z`; `Ctrl+Y` ou `Ctrl+Shift+Z` |
| Buscar | `Ctrl+F` |
| [Corrigir](./documento.md#corrigir-um-erro) o **Erro** mostrado | `Ctrl+.` |
| Na busca: próximo; anterior; fechar | `Enter`; `Shift+Enter`; `Esc` |
| Aumentar; diminuir; voltar ao padrão | `Ctrl++`; `Ctrl+-`; `Ctrl+0` |

- No Texto, os três últimos mudam a preferência de tamanho da letra em 1 px, e `Ctrl+0` volta a 13 px. A mudança fica salva e vale para todas as abas.
- No Diagrama, mudam o zoom, e `Ctrl+0` volta a 100%. Na Árvore e na Tabela, não fazem nada.
- `Ctrl` com a roda do mouse age no painel sob o ponteiro.
- Na lista de resultados das Visões, `↓` e `↑` também passam ao próximo e ao anterior.

### Só no Texto

`Ctrl+H` substitui, `Tab` e `Shift+Tab` indentam, e valem as demais teclas de edição do GPUI Kit.

### Nas Visões

| Ação | Atalho |
|---|---|
| Navegar. Na Árvore, `←` e `→` recolhem e expandem. Na Tabela, passam às colunas | setas |
| Sem **Seleção**, selecionar o item do cursor do Texto | `Enter` |
| Editar chave, menos na Tabela; editar valor | `F2`; `Enter` |
| Inserir valor depois do **Campo** ou, na Tabela, linha depois da selecionada | `Insert` |
| Mover o Campo ou, na Tabela, a linha | `Alt+↑` e `Alt+↓` |
| **Recolher** ou expandir, menos na Tabela | `Espaço` |
| Só no Diagrama: abrir o próximo **Lote**, na linha dele | `Espaço` ou `Enter` |
| Só no Diagrama: abrir a lista de chaves, na linha "N **Campos ocultos**" | `Espaço` ou `Enter` |
| Copiar | `Ctrl+C` |
| Apagar | `Delete` ou `Backspace` |
| Subir a **Seleção** e limpar. Na Árvore, só limpar | `Esc` |
| Só no Diagrama: enquadrar tudo | `Ctrl+9` |

### Só no menu

"Salvar tudo", inserir antes (na Tabela, também a linha), inserir objeto ou array e trocar tipo.

### Na lista de Violações

`↑`, `↓`, `Home` e `End` passam pelas linhas, `Enter` leva o foco ao local e `Esc` fecha a lista.

## Histórico

Ticket: [acessibilidade e atalhos](https://github.com/edalcin/openJSONeditor/issues/26).
