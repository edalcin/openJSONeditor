---
type: Research
title: Bibliotecas de interface nativa em Rust
description: Comparação de egui, iced, Slint e gpui para um editor de texto ao lado de um canvas de nós no Windows, com medições, riscos e perguntas abertas.
---

# Bibliotecas de interface nativa em Rust

Pesquisa do ticket [#3](https://github.com/edalcin/openJSONeditor/issues/3), feita em 2026-12-20. Reúne fatos e riscos; não escolhe uma biblioteca.

## Resumo

- **O editor de texto separa as candidatas mais que o canvas.** Com 5 MB (288 mil linhas), digitar um caractere custou, só em CPU: 0,6 a 1,1 ms no gpui com GPUI Kit sem dobra de código, 27 a 30 ms com dobra, cerca de 120 ms no `TextEdit` do egui e 3 s no `TextEdit` do Slint **[E]**. Um quadro a 60 Hz dura 16,7 ms.
- **iced:** digitar é rápido, mas abrir 5 MB no `text_editor` levou cerca de 7 s **[E]**. A versão publicada não tem desfazer nem suporte a leitor de tela.
- **gpui mudou de situação:** ganhou repositório próprio, documentação e versão 0.3.0 no crates.io em 2026-12-09. Com o GPUI Kit, é a única em que medimos um editor de código pronto dentro da meta de 60 quadros por segundo, desde que sem dobra de código. É também a opção mais pesada e recente, e tem defeitos abertos no Windows.
- **Canvas:** as quatro permitem desenhar nós e linhas. Nenhuma foi testada com 50 mil **Nós**; isso fica para o protótipo. No Slint, o descarte do que está fora da tela teria de ser feito por nós.
- **Fins de linha misturados:** os componentes de texto padrão das quatro preservaram o texto carregado **[E]**. O `iced-code-editor` não: trocou todos por CRLF **[E]**. Copiar o estilo da linha vizinha ao teclar Enter ficará por nossa conta.
- **Exportação PNG/SVG:** nenhuma oferece exportar o diagrama inteiro em SVG. Um caminho próprio atende a todas.

## Como ler

- **[E]**: medido ou observado em [experimentos](#experimentos) descartáveis.
- Com link: documentado na fonte indicada.
- "Dedução": conclusão nossa, sem teste.

Versões, datas, licenças e Rust mínimo vêm da API do crates.io (`https://crates.io/api/v1/crates/<nome>`), consultada em 2026-12-20.

## Visão geral

| | [egui](https://crates.io/crates/egui) | [iced](https://crates.io/crates/iced) | [Slint](https://crates.io/crates/slint) | [gpui](https://crates.io/crates/gpui) + [GPUI Kit](https://crates.io/crates/gpui-kit) |
|---|---|---|---|---|
| Versão | 0.38.1 (2026-12-15) | 0.14.0 (2025-12-07) | 1.19.1 (2026-11-24) | 0.3.0 (2026-12-09) + 1.0.0 (2026-12-14) |
| Licença | MIT ou Apache-2.0 | MIT | GPL-3.0, gratuita com atribuição, ou comercial | Apache-2.0 |
| Rust mínimo | 1.95 | 1.88 | 1.95 | Não declarado; [segue o estável mais recente](https://github.com/zed-industries/gpui#pre-10-status). Não compilou no 1.96 **[E]** |
| Estabilidade | 0.x; seção de quebras no [changelog](https://github.com/emilk/egui/blob/0.38.1/CHANGELOG.md) | 0.x; declara-se [experimental](https://github.com/iced-rs/iced/blob/0.14.0/README.md) | Série 1.x | gpui: 0.x, [pode quebrar a cada versão](https://gpui.rs/docs/reference/versioning/). Kit: [API estável na 1.x](https://github.com/longbridge/gpui-kit/releases/tag/v1.0.0) |
| Ritmo | Seis versões desde agosto | Nenhuma em um ano; `master` ativo | Dez versões em 2026 | gpui: 0.2.2 em 2025-10, depois 0.3.0. Kit: quase semanal |
| Modelo | Imediato: refaz a interface a cada quadro | Estado, mensagem e visão | Linguagem própria `.slint` + Rust | Visões e elementos em Rust |

## Editor de texto

| Necessidade | egui `TextEdit` | iced `text_editor` | Slint `TextEdit` | GPUI Kit `Editor` |
|---|---|---|---|---|
| Cores por trecho | [Sim, por função de layout](https://github.com/emilk/egui/blob/0.38.1/crates/egui/src/widgets/text_edit/builder.rs) | [Sim, por `Highlighter`](https://github.com/iced-rs/iced/blob/0.14.0/core/src/text/editor.rs) | Não há na [API](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/textedit/) | Sim; [tree-sitter ou syntect](https://github.com/longbridge/gpui-kit/blob/v1.0.0/website/component/editor.md) |
| Números de linha | [`egui_code_editor`](https://crates.io/crates/egui_code_editor) | [`iced-code-editor`](https://crates.io/crates/iced-code-editor) | Não | [Sim](https://github.com/longbridge/gpui-kit/blob/v1.0.0/website/component/editor.md) |
| Desfazer | [Sim](https://github.com/emilk/egui/blob/0.38.1/crates/egui/src/widgets/text_edit/state.rs) | [Não na 0.14](https://docs.rs/iced/0.14.0/iced/widget/text_editor/enum.Edit.html); [já está no `master`](https://github.com/iced-rs/iced/pull/3396) | [Sim](https://github.com/slint-ui/slint/blob/v1.19.1/CHANGELOG.md) | Sim |
| Marcar erro no trecho | À mão, no layout | No `iced-code-editor` | Não | [Diagnósticos e decorações](https://github.com/longbridge/gpui-kit/blob/v1.0.0/website/component/editor.md) |
| Busca, dobra de código | À mão | No `iced-code-editor` | À mão | [Incluídas](https://github.com/longbridge/gpui-kit/blob/v1.0.0/website/component/editor.md) |
| Onde fica o texto | Na nossa `String` | Dentro do componente, por linhas | Dentro do componente | Dentro do componente, em `Rope` |

### Medições [E]

Tempo de CPU em milissegundos, em um Ryzen 9 9950X3D. É uma máquina muito rápida: **em computador comum, os tempos serão maiores**. O que foi cronometrado difere entre as linhas, portanto servem para ordem de grandeza.

| Componente | Abrir 5 MB | Quadro parado, 5 MB | Digitar, 1 MB | Digitar, 5 MB | Digitar, 50 MB |
|---|---:|---:|---:|---:|---:|
| egui `TextEdit`, sem cores | 513 | 17–25 | 16–19 | 119–149 | 1.406–1.518 |
| egui `TextEdit`, com cores | 607 | 54–63 | 39–43 | 210–239 | não medido |
| iced `text_editor`, sem cores | 7.238 | < 0,1 | < 0,1 | ≤ 0,1 | ≤ 0,6 |
| Slint `TextEdit` | 2.620 | não medido | 549–597 | 2.925–3.006 | não medido |
| GPUI Kit, JSON, sem dobra | 20 | 0,2–0,4 | não medido | 0,6–1,1 | 0,6–0,8 |
| GPUI Kit, JSON, com dobra | 20 | 0,2–0,5 | 6–9 | 27–30 | 278–299 |

O que entra em cada medida:

- **egui:** quadro completo da interface e conversão em triângulos, sem placa de vídeo. As cores vinham de uma função simples, refeita a cada quadro; guardar o resultado reduziria o custo parado.
- **iced:** só o buffer de texto e o layout, sem desenhar a janela. Abrir soma 2.233 ms de carga e 5.005 ms do primeiro layout, medido sem quebra de linha. Com 50 MB, a soma passou de 70 s.
- **Slint:** quadro completo com o renderizador por software.
- **GPUI Kit:** edição e montagem da cena em uma janela oculta, sem a apresentação na placa de vídeo. Não conferimos o resultado na tela, nem se as cores já estavam aplicadas. A dobra é ligada por opção.

### O que isso significa

- **egui:** o `TextEdit` processa o documento inteiro. Como o modo é imediato, o custo do quadro parado também pesa ao mover o canvas. Atingir a meta exige um editor próprio que desenhe só as linhas visíveis (dedução). O `egui_code_editor` [usa o próprio `TextEdit`](https://github.com/p4ymak/egui_code_editor/blob/master/src/lib.rs), portanto tende a herdar o limite.
- **iced:** o problema é abrir, não digitar. O [`iced-code-editor`](https://github.com/LuDog71FR/iced-code-editor) guarda o texto de outra forma e carregou 5 MB em 19 ms **[E]**; desenho e digitação não foram medidos. É um projeto pequeno: 3.885 downloads recentes.
- **Slint:** a equipe reconhece que [cada tecla refaz o documento inteiro](https://github.com/slint-ui/slint/pull/12737) e que [falta uma estrutura melhor para edição](https://github.com/slint-ui/slint/issues/10087). Seria preciso um editor próprio.
- **GPUI Kit:** acima de 256 KB, a análise de cores [sai da edição síncrona](https://github.com/longbridge/gpui-kit/blob/v1.0.0/crates/component/src/highlighter/input_adapter.rs) e termina em segundo plano. A dobra nativa estoura o quadro em 5 MB. Com quebra automática de linha, abrir 5 MB levou 1,7 s **[E]**.

### Fins de linha

Teste com um texto que misturava CRLF e LF **[E]**:

| Componente | Texto carregado | Edição |
|---|---|---|
| egui `TextEdit` | Preservado | Colar converte CRLF em LF ([código](https://github.com/emilk/egui/blob/0.38.1/crates/egui-winit/src/lib.rs)) |
| iced `text_editor` | Preservado | Enter inseriu LF; colar preservou CRLF e LF |
| `iced-code-editor` | **Alterado:** tudo virou CRLF | [Guarda um só estilo por documento](https://github.com/LuDog71FR/iced-code-editor/blob/main/iced-code-editor/src/buffer/mod.rs) |
| Slint `TextEdit` | Preservado | Enter e colar não testados |
| GPUI Kit `Editor` | Preservado | Enter inseriu LF; inserção por código preservou CRLF |

### Edição vinda do Diagrama

Cada edição no **Diagrama** vira a substituição de um intervalo do **Texto**:

- **egui:** a `String` é nossa; alteramos direto. O histórico de desfazer do componente precisa ser conciliado com o nosso e [guarda cópias do texto inteiro](https://github.com/emilk/egui/blob/0.38.1/crates/egui/src/widgets/text_edit/state.rs), o que pesa em documentos grandes.
- **iced 0.14:** [não há ação de substituir intervalo](https://docs.rs/iced/0.14.0/iced/widget/text_editor/enum.Edit.html); seria preciso mover o cursor, selecionar e colar.
- **Slint:** a API do componente expõe o texto inteiro e a seleção. Trocar o texto inteiro custou 2,6 s em 5 MB **[E]**.
- **GPUI Kit:** há inserção e substituição com [desfazer integrado](https://github.com/longbridge/gpui-kit/blob/v1.0.0/crates/base/src/input/base/state.rs). Trocar vários intervalos por textos diferentes em um só passo ainda é um [pedido aberto](https://github.com/longbridge/gpui-kit/issues/4881).

## Canvas

| | egui | iced | Slint | gpui |
|---|---|---|---|---|
| Desenho livre | `Painter`: formas, curvas, texto | [`canvas`](https://docs.rs/iced/0.14.0/iced/widget/canvas/index.html) | Elementos, `Path`, ou imagem gerada por nós | [`canvas` e funções de pintura](https://github.com/zed-industries/gpui/blob/main/crates/gpui/examples/painting.rs) |
| Zoom | Contêiner [`Scene`](https://docs.rs/egui/0.38.1/egui/containers/struct.Scene.html) | Escala no `Frame` | [`transform-scale`](https://docs.slint.dev/latest/docs/slint/reference/common/) | Sem escala geral; [proposta aberta](https://github.com/zed-industries/gpui/pull/851) |
| Texto ao ampliar | **Borrado** com `Scene` ([issue](https://github.com/emilk/egui/issues/4813)); nítido se desenhado no tamanho final (dedução) | O [código](https://github.com/iced-rs/iced/blob/0.14.0/wgpu/src/geometry.rs) redimensiona a fonte; nítido (dedução) | Não confirmado | Nítido se calcularmos tamanhos por conta própria (dedução) |
| Fora da tela | Teste de visibilidade na mão | Na mão; há cache de geometria | Na mão; só a [`ListView`](https://github.com/slint-ui/slint/blob/v1.19.1/docs/astro/src/content/docs/reference/std-widgets/views/listview.mdx) cria apenas itens visíveis | Na mão; formas fora do recorte são [descartadas ao pintar](https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/window.rs) |
| Editar sobre o nó | Componente posicionado | Camada sobre o canvas | Componente posicionado | Elemento posicionado |

- Em todas, com 50 mil **Nós** é preciso um índice espacial próprio para achar os visíveis (dedução).
- O [`egui-snarl`](https://github.com/zakarumych/egui-snarl) 0.13.0 traz um editor de grafos, mas avisa que o zoom tem "alguns artefatos". Essa versão [depende do egui 0.37](https://github.com/zakarumych/egui-snarl/blob/main/Cargo.toml), não do 0.38.
- O renderizador por software do Slint [não suporta escala nem rotação](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/), o que exclui essa opção mais simples para um canvas com zoom por `transform-scale`.
- No gpui, zoom contínuo gera letras em muitos tamanhos. Há um [relato aberto](https://github.com/zed-industries/gpui/issues/110) de consumo alto de memória no atlas de letras no Windows, feito na 0.2.2 em ARM64.

### Exportação

- [egui](https://github.com/emilk/egui/blob/0.38.1/crates/egui/src/viewport.rs) e [iced](https://github.com/iced-rs/iced/blob/0.14.0/runtime/src/window.rs) capturam a janela; o Slint tem [`take_snapshot`](https://github.com/slint-ui/slint/blob/v1.19.1/internal/core/api.rs). No gpui, a captura só existe [com o recurso de testes](https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/window.rs).
- A captura mostra a janela, não o **Diagrama** inteiro. Gerar o SVG por código próprio e converter para PNG com [`resvg`](https://crates.io/crates/resvg) 0.51.0 independe da biblioteca (dedução).

## Windows

| | egui | iced | Slint | gpui |
|---|---|---|---|---|
| Janela e entrada | [winit 0.30](https://github.com/emilk/egui/blob/0.38.1/Cargo.toml) | [winit 0.30](https://github.com/iced-rs/iced/blob/0.14.0/Cargo.toml) | [winit 0.30](https://github.com/slint-ui/slint/blob/v1.19.1/internal/backends/winit/Cargo.toml) | Win32 próprio |
| Desenho | OpenGL ou wgpu | wgpu ou CPU | OpenGL, wgpu, Skia ou CPU | [Direct3D 11](https://gpui.rs/docs/platforms/windows/) e DirectWrite |
| IME | Sim; [redimensionar a janela interrompe a composição](https://github.com/emilk/egui/issues/9308) | [Desde a 0.14](https://github.com/iced-rs/iced/blob/0.14.0/CHANGELOG.md); [defeito com japonês](https://github.com/iced-rs/iced/issues/3189) | [Sim](https://github.com/slint-ui/slint/blob/v1.19.1/CHANGELOG.md) | [Sim](https://github.com/zed-industries/gpui/blob/main/crates/gpui_platform_windows/src/window/events.rs); [não cancela a composição ao perder o foco](https://github.com/zed-industries/gpui/issues/218) |
| Diálogos de arquivo | Crate [`rfd`](https://crates.io/crates/rfd) | `rfd` | `rfd`; [nativo é pedido aberto](https://github.com/slint-ui/slint/issues/9781) | [Incluídos](https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/platform.rs) |
| Soltar arquivo na janela | [Sim](https://github.com/emilk/egui/blob/0.38.1/crates/egui-winit/src/lib.rs) | [Sim](https://github.com/iced-rs/iced/blob/0.14.0/core/src/window/event.rs) | [Sim, recurso recente](https://github.com/slint-ui/slint/pull/13527) | [Sim](https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/interactive.rs) |
| Leitor de tela | [AccessKit](https://github.com/emilk/egui/blob/0.38.1/README.md) | **Não**; [pedido aberto](https://github.com/iced-rs/iced/issues/552) | [AccessKit](https://github.com/slint-ui/slint/blob/v1.19.1/internal/backends/winit/Cargo.toml) | [AccessKit](https://github.com/zed-industries/gpui/blob/main/docs/src/app/accessibility.md), mas [acionar botões falha](https://github.com/zed-industries/gpui/issues/826) |

- Um canvas desenhado livremente não fica acessível sozinho em nenhuma delas; os **Nós** teriam de ser descritos à parte (dedução).
- Área de transferência e DPI alto não foram testados em nenhuma. O código das quatro trata os dois casos.
- O gpui tem outro [relato aberto](https://github.com/zed-industries/gpui/issues/126): a janela para de se atualizar por segundos com uma tecla mantida pressionada. Afeta diretamente um editor e não tentamos reproduzir.
- Em compilação final, o gpui precisa do `fxc.exe`, parte do [SDK do Windows](https://gpui.rs/docs/platforms/windows/).

## Tamanho e compilação [E]

Janela mínima com área de texto e uma forma desenhada, para Windows x64, com Rust 1.100.1 e perfil otimizado para tamanho. Compilação do zero, com dependências já baixadas e 32 threads. "Crates" conta as de uso normal, com o próprio programa.

| Opção | Executável | Compilação | Crates |
|---|---:|---:|---:|
| Programa vazio | 0,1 MB | 1 s | 1 |
| iced, CPU (`tiny-skia`) | 2,7 MB | 37 s | 107 |
| egui, OpenGL | 4,5 MB | 48 s | 112 |
| iced, wgpu | 6,2 MB | 52 s | 166 |
| gpui puro, sem editor | 7,7 MB | 86 s | 246 |
| egui, wgpu | 7,8 MB | 59 s | 141 |
| Slint, FemtoVG | 9,6 MB | 59 s | 240 |
| Slint, CPU | 9,7 MB | 55 s | 233 |
| GPUI Kit, editor e tree-sitter | 14,2 MB | 152 s | 370 |

Só o GPUI Kit inclui editor de código completo. As demais cresceriam com o que falta.

## Riscos por candidata

| Candidata | Enfraquece | Pode eliminar |
|---|---|---|
| egui | Zoom borrado com `Scene`; quebras frequentes de API; interface refeita a cada quadro | Não aceitar escrever um editor de texto próprio |
| iced | Um ano sem versão nova; sem desfazer na 0.14; editor de terceiros altera fins de linha | Exigir leitor de tela; não aceitar carga de 7 s nem editor próprio |
| Slint | Licença exige decisão; linguagem adicional; sem cores por trecho no `TextEdit`; descarte do canvas na mão | Não aceitar escrever um editor de texto próprio |
| gpui + GPUI Kit | Maior binário e mais dependências; gpui 0.3.0 tem 11 dias; Rust sempre recente; zoom na mão; defeitos no Windows | Travamento com tecla mantida se confirmado no protótipo; teto rígido de tamanho ou dependências |

Sobre a licença do Slint ([texto oficial](https://github.com/slint-ui/slint/blob/v1.19.1/LICENSE.md)): para código aberto, pode-se usar a GPLv3 e manter nossos arquivos em MIT ou Apache-2.0. A licença gratuita para uso proprietário exige informar o uso do Slint. Isso se liga ao ticket [#9](https://github.com/edalcin/openJSONeditor/issues/9).

## Outras opções

| Opção | Situação | Ressalva |
|---|---|---|
| [Freya](https://github.com/freya-rs/freya) | 0.5.4; 0.6 em alfa (2026-12-13). Tem [editor de código](https://crates.io/crates/freya-code-editor) com `Rope` e tree-sitter | Depende do Skia; não medida. É a alternativa mais próxima do que precisamos |
| [Xilem/Masonry](https://github.com/linebender/xilem) | 0.5.0 (2026-12-03) | Declara-se experimental; exige Rust 1.100 |
| [Vizia](https://github.com/vizia/vizia) | 0.5.0 (2026-12-12), com AccessKit | Uso pequeno: 1.110 downloads recentes |
| [windows-reactor](https://github.com/microsoft/windows-rs/tree/master/crates/libs/reactor) | 0.101.0 (2026-11-30), da Microsoft, sobre WinUI 3 | Prévia; por padrão depende do Windows App Runtime instalado |
| [gpui-ce](https://github.com/gpui-ce/gpui-ce) | 0.3.0 (2026-10-20), versão comunitária do gpui | Uso bem menor que o original |
| [Floem](https://github.com/lapce/floem) | Última versão no crates.io: 0.2.0, de 2024-11 | Repositório ativo, sem publicação há dois anos |

## O que não foi confirmado

- Fluidez do canvas com 50 mil **Nós**, em qualquer biblioteca.
- Digitação real: teclado ABNT2, teclas mortas (`´` + `a`), IME e leitor de tela. Nada disso foi testado à mão.
- Desempenho em máquina modesta, sem placa de vídeo ou por área de trabalho remota.
- Memória usada por cada opção.
- Nitidez do texto ampliado no Slint, no iced e no gpui, vista na tela.
- Os defeitos citados do gpui no Windows foram lidos nos relatos, não reproduzidos.
- Linha única muito longa, como JSON minificado de 5 MB. O GPUI Kit tem [código específico](https://github.com/longbridge/gpui-kit/blob/v1.0.0/crates/base/src/input/base/long_lines.rs) para isso; nenhuma foi medida.
- Desenho e digitação no `iced-code-editor` e no editor do Freya.
- Data da próxima versão do iced.

## Perguntas abertas

1. Aceitamos escrever e manter um editor de texto próprio? A resposta decide se egui e Slint continuam viáveis.
2. Leitor de tela é requisito da v1? Se for, o iced 0.14 sai.
3. Há teto de tamanho do executável ou de dependências? O GPUI Kit chega a 14 MB e 370 crates.
4. Dobra de código no **Texto** é necessária na v1? No GPUI Kit, ela estoura o quadro em 5 MB.
5. A licença do projeto (#9) é compatível com as opções do Slint?
6. Aceitamos depender de uma versão do gpui publicada há dias, sem promessa de estabilidade?

## Sugestão de testes para o protótipo

1. Canvas com 50 mil **Nós**, zoom contínuo e arraste, ao lado de 5 MB de texto.
2. Tecla mantida pressionada por 15 s e acentuação em teclado ABNT2.
3. JSON minificado de 5 MB em uma linha.
4. Repetir em um computador modesto.

## Experimentos

Executados em 2026-12-20, em um Ryzen 9 9950X3D com Windows 11, com código descartável mantido fora do repositório. O Rust 1.100.1 foi instalado em pasta temporária, sem alterar o da máquina (1.96.0).

- **Carga:** array de objetos pequenos, indentado com dois espaços, com 1, 5 e 50 MB.
- **Repetições:** de três a cinco edições por caso; as tabelas mostram a faixa observada. No GPUI Kit, foi descartada a primeira edição, feita antes de a análise em segundo plano terminar. Não houve tratamento estatístico.
- **Posição da edição:** no começo do documento no GPUI Kit e no iced. No egui e no Slint, onde o cursor ficou ao receber o foco.
- **Tamanho:** `opt-level = "s"`, `lto = "thin"`, uma unidade de geração de código, `strip` e `panic = "abort"`.
- **Desempenho:** perfil `release` padrão do Cargo.
