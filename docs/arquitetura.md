---
type: Architecture
title: Arquitetura da v1
description: Divisão do openJSONeditor em crates e módulos, execução em segundo plano e fronteiras testáveis, em diagramas C4.
tags: [arquitetura, c4, rust]
---

# Arquitetura da v1

Arquitetura em implementação, uma fatia por vez; o que já existe está em [Próximos passos](./proximosPassos.md). O comportamento do produto está na [Especificação da v1](./especificacao/index.md). Os motivos estão nas ADRs [0001](./adr/0001-interface-com-gpui-kit.md), [0002](./adr/0002-texto-como-fonte-unica.md) e [0003](./adr/0003-nucleo-sincrono-sem-interface.md), e as decisões em [Definir a arquitetura](https://github.com/edalcin/openJSONeditor/issues/24).

## Contexto

```mermaid
C4Context
    title Contexto do openJSONeditor
    Person(usuario, "Usuário", "Edita arquivos JSON")
    System(editor, "openJSONeditor", "Editor de JSON como Texto e Diagrama")
    System_Ext(windows, "Windows", "Arquivos, área de transferência, aplicativos padrão e instalador")
    System_Ext(github, "GitHub Releases", "Versões publicadas em .msi")
    Rel(usuario, editor, "Abre, edita e salva")
    Rel(editor, windows, "Lê, grava e registra")
    Rel(editor, github, "Procura e baixa versões, só a pedido", "HTTPS")
```

## Contêineres

Um só processo, com uma instância por usuário.

```mermaid
C4Container
    title Contêineres do openJSONeditor
    System_Ext(arquivos, "Arquivos do usuário", "Documentos e schemas em disco")
    Person(usuario, "Usuário", "Edita arquivos JSON")
    System_Ext(github, "GitHub Releases", "Versões em .msi")
    System_Boundary(sistema, "openJSONeditor") {
        ContainerDb(preferencias, "Preferências", "JSON em %APPDATA%", "Configurações do usuário")
        Container(exe, "openJSONeditor.exe", "Rust, GPUI Kit", "Interface e núcleo no mesmo processo")
        ContainerDb(dados, "Dados locais", "Arquivos em %LOCALAPPDATA%", "Recentes, exportação, sessão, Rascunhos e log")
    }
    Rel(usuario, exe, "Usa")
    Rel(exe, preferencias, "Lê e grava")
    Rel(exe, dados, "Lê e grava")
    Rel(exe, arquivos, "Lê; grava só por ação explícita")
    Rel(exe, github, "Baixa a pedido", "WinHTTP")
    UpdateRelStyle(exe, github, $offsetX="-60", $offsetY="-50")
```

## Componentes

O workspace tem duas crates. A `app` depende da `core`; a `core` não depende de gpui.

```mermaid
C4Component
    title Componentes do executável
    Container_Boundary(app, "Crate app") {
        Component(interface, "Interface", "GPUI Kit", "Texto, Visões, abas, diálogos e tradução")
        Component(tarefas, "Tarefas", "Executor do gpui", "Roda o núcleo em segundo plano e descarta resultados antigos")
    }
    Container_Boundary(core, "Crate core") {
        Component(logica, "Lógica pura", "Rust", "Análise, edição, projeção, layout, busca, exportação e JSON Schema")
        Component(externo, "Mundo externo", "Rust, API do Windows", "Arquivos, perfil e atualização")
    }
    Rel(interface, tarefas, "Pede trabalho")
    Rel(tarefas, logica, "Chama")
    Rel(tarefas, externo, "Chama")
```

| Módulo da `core` | Grupo | Responsabilidade |
|---|---|---|
| análise | lógica pura | Texto para estrutura com posições, **Erros** e **Avisos** |
| conteúdo | lógica pura | Última versão sem Erro do Texto, e o reconhecimento dos seus itens depois de uma edição |
| edição | lógica pura | Ação do usuário para troca de um trecho do Texto |
| digitação | lógica pura | O que `Enter` insere no Texto: fim de linha e recuo |
| projeção | lógica pura | Estrutura para **Nós**, **Campos** e **Conexões** |
| layout | lógica pura | Tamanho e posição dos Nós, traçado das Conexões e texto exibido em cada Campo |
| busca | lógica pura | Busca do Diagrama |
| arvore | lógica pura | Linhas da **Árvore**: os ramos expandidos, a linha de um item ou de uma posição do Texto, e como acompanham uma versão nova |
| tabela | lógica pura | Linhas, colunas e células da **Tabela**, o tipo de um valor novo em cada coluna e o array que ela mostra para uma Seleção |
| chaves | lógica pura | Nomes de chave do Documento, com a contagem, para escolher os **Campos ocultos** |
| exportação | lógica pura | SVG próprio, e PNG pelo `resvg`, que lê as fontes instaladas no Windows |
| JSON Schema | lógica pura | Leitura do schema com seus `$ref`, e **Violações**; o carregador de arquivos entra como parâmetro. Também gera um schema e resolve os `$ref`, em um texto novo escrito a partir do original, para manter a ordem e os números como estão |
| arquivos | mundo externo | Leitura, codificação, gravação segura, comparação com o disco e vigia das pastas |
| instância | mundo externo | Primeira execução, ou entrega dos caminhos à que já existe |
| diálogo | mundo externo | "Abrir" do Windows, onde salvar uma imagem e a pasta Documentos |
| perfil | mundo externo | Preferências, recentes, escolhas da exportação, Campos ocultos, arranjo das Visões e schema por arquivo, sessão, **Rascunhos** e log. Confere e edita o arquivo de preferências pela **análise** e pela **edição** |
| atualização | mundo externo | Consulta, download, SHA-256 e `msiexec` |
| idioma | mundo externo | Idioma de exibição do Windows e a tradução que ele escolhe |

Regras de dependência:

- A lógica pura não usa os módulos do mundo externo.
- Os módulos do mundo externo recebem as pastas por parâmetro, e os testes usam pastas temporárias.
- `unsafe` é proibido fora dos módulos que chamam a API do Windows.
- A `core` devolve erros estruturados. Só a `app` traduz, com `rust-i18n`.

## Da tecla ao Diagrama

```mermaid
sequenceDiagram
    participant E as Editor de Texto
    participant A as app
    participant C as core
    E->>A: trechos alterados
    A->>A: revisão + 1 e remapeia Seleção e Recolher
    alt nenhuma análise em andamento
        A->>C: Texto da revisão N, em segundo plano
        C-->>A: Diagrama da revisão N
    else análise em andamento
        A->>C: cancela a atual
        A->>A: analisa o Texto mais novo quando ela parar
    end
    alt revisão N ainda é a atual
        A->>A: mostra o Diagrama
    else Texto já mudou
        A->>A: descarta e analisa de novo
    end
```

- A `core` só tem funções síncronas. As demoradas recebem um sinal de cancelamento.
- Cada Documento tem no máximo uma análise em andamento. Uma mudança no Texto a cancela, porque o resultado seria descartado.
- A projeção e o layout rodam no mesmo trabalho da análise. Abrir um **Lote** refaz só os dois, sobre a última versão sem Erro.
- O Diagrama guarda posições no Texto, não cópias: o texto de cada Campo é decodificado e quebrado só ao desenhar.
- Entre duas versões, um item é reconhecido pela posição no Texto, movida pelas trocas do editor. Uma ação do Diagrama diz também para onde foi cada item. Se o começo de um item foi reescrito no editor, vale o caminho no Documento.
- A `core` recebe `&str`. A cópia da `Rope` do editor é convertida em segundo plano.
- Gravações do mesmo arquivo rodam uma por vez, em ordem.
- O layout mede os Nós por contagem de colunas da fonte monoespaçada, com `unicode-width`, sem depender da interface.

## Exportação

- O PNG é desenhado em faixas de 256 pixels de altura. Cada uma tem o seu SVG, escrito pelo mesmo código, só com o que aparece nela. Assim, a memória não cresce com a altura da imagem, e entre duas faixas há como informar o andamento e cancelar, o que o `resvg` não oferece.
- As cores entram por parâmetro: a `core` não conhece os temas.

## Edição e desfazer

- Toda mudança entra pelo editor de Texto do GPUI Kit, que guarda o único histórico do Documento.
- Uma ação no Diagrama vira a troca de um trecho contínuo. Ela é calculada sobre a versão mostrada no Diagrama e recusada se o Texto já mudou.
- `Ctrl+Z` com foco em outra Visão aciona o desfazer do editor.
- Uma recarga do disco troca só o trecho que mudou, sem dividir um caractere nem um CRLF.
- O editor nunca fica em somente leitura, porque isso apaga o histórico.

## Sessão, Rascunhos e disco

- A cada segundo, a `app` compara o que está em disco com as abas e grava só o que mudou, em segundo plano: a sessão (`sessao.json`) e um arquivo por Documento alterado, em `rascunhos`.
- Cada Rascunho traz no cabeçalho o caminho, a codificação e a versão do arquivo sobre a qual foi feito. Assim, vale mesmo sem a sessão: o que ela não conhece vira uma aba.
- Os pedidos de um mesmo Rascunho são numerados, para que gravar com atraso não desfaça um apagar mais novo.
- A versão de um arquivo é o tamanho, a data e um resumo FNV-1a do conteúdo. O arquivo só é lido quando o tamanho ou a data muda, e só outro resumo conta como mudança.
- Cada pasta com arquivo aberto tem uma vigia do Windows, em uma thread própria. O aviso não diz o que mudou: ele só pede a conferência, que também ocorre ao voltar para a janela.
- Uma instância que não conseguiu falar com a primeira não lê nem grava a sessão, que tem outra dona.

## Integração com o Windows

- **Instância única:** *named pipe* restrito ao usuário, que só um processo consegue criar e que recebe os caminhos a abrir. O nome vem da pasta de dados locais: outro `%LOCALAPPDATA%` tem a sua própria instância. Antes de enviar, a segunda execução confere se o pipe é do mesmo usuário; se não for, ou se ninguém responder em 5 segundos, abre a sua própria janela.
- **Diálogo "Abrir":** próprio, por COM, porque o do gpui não aceita a pasta em que começa. Roda em uma thread só dele.
- **Rede:** só no módulo de atualização, por WinHTTP, com os certificados e o proxy do sistema. O WinHTTP roda em modo assíncrono por dentro da função síncrona, para que o cancelamento funcione mesmo com o servidor parado. HTTP sem TLS só é aceito em `127.0.0.1`, para os testes.
- **Fim da sessão do Windows:** o gpui encerra o processo sem esperar tarefas. Por isso, os últimos Rascunhos são gravados ali mesmo, na thread da interface.
- **Log:** `registro.txt`, até 1 MB em `%LOCALAPPDATA%`, com erros e falhas inesperadas. Nunca grava conteúdo nem caminho de arquivo, e omite a mensagem original das falhas inesperadas, que pode conter um trecho do Texto.

## Testes e desempenho

- Os testes automáticos ficam na `core` e rodam a cada push: exemplos escolhidos, JSONTestSuite e testes de propriedade.
- A `app` não tem testes automáticos. O ciclo completo de desfazer é conferido com o aplicativo em execução, no início da implementação e antes de cada versão.
- Não há benchmarks. Os tempos e o limite de memória são metas de projeto, reunidas em [Qualidade e aceite](./especificacao/qualidade-e-aceite.md#metas-de-desempenho).
- Acima de 5 MB, a validação por JSON Schema roda ao abrir e depois de 1 segundo sem digitar.
