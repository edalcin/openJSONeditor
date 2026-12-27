<p align="center">
  <img src="recursos/icone.svg" alt="Ícone do openJSONeditor" width="128" height="128">
</p>

<h1 align="center">openJSONeditor</h1>

<p align="center">
  <strong>Veja seus dados JSON ganharem forma.</strong><br>
  Texto e diagrama lado a lado, em um aplicativo nativo e local para Windows.
</p>

<p align="center">
  <a href="https://github.com/edalcin/openJSONeditor/actions/workflows/ci.yml"><img src="https://github.com/edalcin/openJSONeditor/actions/workflows/ci.yml/badge.svg?branch=main" alt="Situação da CI"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4" alt="Windows 10 e 11, x64">
  <img src="https://img.shields.io/badge/Rust-1.100-B7410E?logo=rust" alt="Rust 1.100">
  <a href="#licença"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT%20ou%20Apache--2.0-2EA44F" alt="Licença MIT ou Apache-2.0"></a>
</p>

<p align="center">
  <a href="#o-que-já-funciona">Recursos</a> ·
  <a href="#instalar">Instalar</a> ·
  <a href="#atalhos">Atalhos</a> ·
  <a href="#como-funciona-por-dentro">Arquitetura</a> ·
  <a href="#compilar">Compilar</a> ·
  <a href="#roteiro">Roteiro</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/visao-escuro.png">
  <img src="docs/imagens/visao-claro.png" alt="Janela do openJSONeditor com o texto JSON à esquerda e o diagrama correspondente à direita">
</picture>

O openJSONeditor transforma um arquivo JSON em um diagrama vivo. Você edita onde for mais natural, digitando ou direto nas caixas, e o outro lado acompanha. Não há conta, nuvem nem envio de arquivos.

> [!NOTE]
> **Em desenvolvimento.** As versões `0.x` já podem ser [instaladas](#instalar) e se atualizam pelo próprio aplicativo. O que falta está no [Roteiro](#roteiro).

## O que já funciona

### Texto e diagrama em sincronia

Clique em uma caixa ou linha do diagrama: o trecho é destacado no texto, e os ramos sem relação esmaecem. No sentido contrário, mova o cursor no texto e o diagrama vai até o ponto correspondente.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/selecao-escuro.png">
  <img src="docs/imagens/selecao-claro.png" alt="Uma espécie selecionada no diagrama, com o trecho destacado no texto e os outros ramos esmaecidos">
</picture>

### Edite e recolha no diagrama

<table>
  <tr>
    <th width="50%">Edição no lugar</th>
    <th width="50%">Ramos recolhidos</th>
  </tr>
  <tr>
    <td><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/edicao-escuro.png">
  <img src="docs/imagens/edicao-claro.png" alt="Caixa de edição aberta sobre um valor do diagrama">
</picture></td>
    <td><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/recolher-escuro.png">
  <img src="docs/imagens/recolher-claro.png" alt="Diagrama com o ramo de espécies recolhido">
</picture></td>
  </tr>
  <tr>
    <td valign="top">Duplo clique em uma chave ou valor, ou <kbd>F2</kbd> e <kbd>Enter</kbd> com a linha selecionada. O que for inválido é recusado com o motivo. A barra ao lado e o botão direito também trocam o tipo, inserem, movem, copiam e apagam.</td>
    <td valign="top">O botão <b>−/+</b>, ou <kbd>Espaço</kbd>, esconde e mostra o que parte de uma linha. A caixa clicada não sai do lugar.</td>
  </tr>
</table>

### Diagrama e árvore lado a lado

O botão **Árvore** mostra o documento também em linhas que se expandem e recolhem, ao lado do diagrama ou no lugar dele, e o arranjo volta ao reabrir o arquivo. O que você seleciona em um aparece no outro e no texto, e as ações de edição são as mesmas.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/arvore-escuro.png">
  <img src="docs/imagens/arvore-claro.png" alt="Texto, diagrama e árvore lado a lado, com o mesmo campo selecionado nos três">
</picture>

### Tabela para arrays de objetos

O botão **Tabela** mostra embaixo o array de objetos que contém a seleção, com uma linha por objeto e uma coluna por chave. Edite as células e insira, mova e apague linhas. Uma chave que falta aparece vazia, diferente de `null`, e digitar nela a cria.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/tabela-escuro.png">
  <img src="docs/imagens/tabela-claro.png" alt="Tabela com as espécies abaixo do diagrama, com uma célula selecionada">
</picture>

### Busca por texto ou por caminho

<kbd>Ctrl</kbd>+<kbd>F</kbd> no diagrama procura em chaves e valores, sem diferenciar maiúsculas nem acentos. Um termo começado por `$` é um caminho, como `$.especies[*].nome` ou `$..lat`. Ramos recolhidos mostram quantos resultados escondem.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/busca-escuro.png">
  <img src="docs/imagens/busca-claro.png" alt="Busca aberta no diagrama, com a lista de resultados e as linhas encontradas em destaque">
</picture>

### Validação com JSON Schema

Associe um schema pelo botão **JSON Schema**, na barra de estado, ou pelo `$schema` do próprio arquivo. O que não cumpre o schema aparece marcado no texto, no diagrama, na árvore e na tabela, e uma lista leva a cada ponto. Valem os drafts 4, 6, 7, 2019-09 e 2020-12, com `$ref` para arquivos locais. Nada é buscado na internet.

O mesmo botão gera um schema a partir do Documento aberto e resolve os `$ref` de um schema, trocando cada um pelo que ele aponta. O resultado abre em uma aba nova.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/validacao-escuro.png">
  <img src="docs/imagens/validacao-claro.png" alt="Documento com quatro violações marcadas no texto e no diagrama, e a lista delas embaixo">
</picture>

### Erros sem sustos

Com o texto incompleto, o diagrama congela na última versão válida e aponta a linha do problema. Você continua navegando por ele e pode salvar mesmo assim.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/erro-escuro.png">
  <img src="docs/imagens/erro-claro.png" alt="Diagrama esmaecido com a faixa Desatualizado, e a barra de estado com o motivo do erro na linha 4">
</picture>

### E mais

| Área | Recursos |
|---|---|
| **Seu arquivo, intacto** | Uma edição no diagrama troca só o trecho tocado, no estilo ao redor. Comentários, recuo, fins de linha, chaves duplicadas e números como `1.10` ficam como foram escritos. |
| **Um só desfazer** | <kbd>Ctrl</kbd>+<kbd>Z</kbd> desfaz mudanças do texto e do diagrama, na ordem em que foram feitas. |
| **Avisos** | Chave repetida, número que perderia precisão, comentários e vírgulas finais, aninhamento profundo. Clique no aviso para ir até ele. |
| **Diagrama** | Zoom de 2% a 400%, cores por ramo, amostra de cores como `#F2C230` e listas longas abertas de 100 em 100 itens. |
| **Campos** | O botão **Campos** oculta do diagrama as chaves que você desmarcar, sem mudar o texto. A escolha volta ao reabrir o arquivo. |
| **Imagem** | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> exporta o diagrama inteiro em PNG ou SVG, com fundo opcional, ou o copia para colar em outro programa. |
| **Texto** | Cores por tipo de valor, números de linha, buscar e substituir. |
| **Abas** | Vários arquivos em uma janela só: pelo menu, arrastando ou pelo Explorer. Os 10 últimos ficam em **Abrir recente**. |
| **Arquivos** | UTF-8 e UTF-16, mantendo a codificação e o BOM. A gravação usa um arquivo temporário, para não corromper o original em caso de falha. |
| **Aparência e idioma** | Tema claro ou escuro e interface em português ou inglês, conforme o Windows ou à sua escolha. A letra do texto vai de 10 a 24 px. |
| **Privacidade** | Funciona sem internet. Nenhum dado é coletado. |

### Tamanho dos arquivos

| Arquivo | O que acontece |
|---|---|
| Até 5 MB e 50 mil caixas | Texto e diagrama. |
| Acima disso, até 512 MB | Abre o texto, editável. O diagrama é gerado se você pedir. |
| Acima de 50 MB | Como acima, com o texto sem cores para economizar memória. |
| Acima de 512 MB | Não abre, e uma mensagem informa o limite. |

Com mais de 512 níveis de aninhamento, só o texto abre.

## Instalar

**Requisitos:** Windows 10 (1903 ou mais novo) ou Windows 11, x64, com placa de vídeo compatível com DirectX 11.

1. Baixe o `.msi` da [versão mais recente](https://github.com/edalcin/openJSONeditor/releases/latest).
2. Execute-o. Ele instala só para o seu usuário, sem pedir administrador, e substitui a versão anterior. Ao terminar, o aplicativo abre.
3. O instalador não tem assinatura digital. Se o SmartScreen avisar, escolha **Mais informações** e **Executar assim mesmo**.

**Atualizar:** em **Menu > Configurações… > Sistema**, clique em **Procurar atualizações** e depois em **Atualizar agora**. O aplicativo confere o arquivo baixado, fecha, instala e reabre com as suas abas. Ele só consulta o GitHub quando você clica.

O aplicativo aparece no menu Iniciar e em **Abrir com** dos arquivos `.json`, sem virar o programa padrão. Para remover, use **Aplicativos instalados** nas Configurações do Windows. Seus dados ficam; para limpá-los, apague as pastas `%APPDATA%\openJSONeditor` e `%LOCALAPPDATA%\openJSONeditor`.

> [!IMPORTANT]
> Fechar não pergunta nada: ao reabrir, as abas voltam com as alterações não salvas, também após uma falha ou um reinício do Windows. Acima de 50 MB, uma falha pode perder cerca de 30 segundos de edição. Se outro programa mudar um arquivo aberto, a aba é recarregada ou pergunta o que fazer.

## Atalhos

| Onde | Ação | Atalho |
|---|---|---|
| Geral | Abrir | <kbd>Ctrl</kbd>+<kbd>O</kbd> |
| | Nova aba; fechar aba | <kbd>Ctrl</kbd>+<kbd>N</kbd>; <kbd>Ctrl</kbd>+<kbd>W</kbd> |
| | Próxima aba; anterior | <kbd>Ctrl</kbd>+<kbd>Tab</kbd>; <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Tab</kbd> |
| | Salvar; salvar como | <kbd>Ctrl</kbd>+<kbd>S</kbd>; <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> |
| | Exportar imagem | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> |
| | Configurações | <kbd>Ctrl</kbd>+<kbd>,</kbd> |
| | Próxima área da janela; anterior | <kbd>F6</kbd>; <kbd>Shift</kbd>+<kbd>F6</kbd> |
| | Menu principal; menu de contexto | <kbd>F10</kbd>; <kbd>Shift</kbd>+<kbd>F10</kbd> ou tecla Menu |
| | Lista de atalhos | <kbd>F1</kbd> |
| | Desfazer; refazer | <kbd>Ctrl</kbd>+<kbd>Z</kbd>; <kbd>Ctrl</kbd>+<kbd>Y</kbd> |
| | Buscar no painel em uso | <kbd>Ctrl</kbd>+<kbd>F</kbd> |
| | Corrigir o erro mostrado | <kbd>Ctrl</kbd>+<kbd>.</kbd> |
| | Na busca: próximo; anterior; fechar | <kbd>Enter</kbd>; <kbd>Shift</kbd>+<kbd>Enter</kbd>; <kbd>Esc</kbd> |
| Texto | Substituir | <kbd>Ctrl</kbd>+<kbd>H</kbd> |
| | Tamanho da letra | <kbd>Ctrl</kbd>+roda, <kbd>Ctrl</kbd>+<kbd>+</kbd> e <kbd>Ctrl</kbd>+<kbd>-</kbd> |
| | Tamanho padrão, 13 px | <kbd>Ctrl</kbd>+<kbd>0</kbd> |
| Diagrama | Linha anterior ou seguinte | <kbd>↑</kbd> <kbd>↓</kbd> |
| | Selecionar o item do cursor do texto, sem seleção | <kbd>Enter</kbd> |
| | Entrar no ramo; voltar | <kbd>→</kbd>; <kbd>←</kbd> |
| | Recolher ou expandir | <kbd>Espaço</kbd> |
| | Escolher os campos, na linha dos ocultos | <kbd>Espaço</kbd> ou <kbd>Enter</kbd> |
| | Editar a chave | <kbd>F2</kbd> ou duplo clique |
| | Editar o valor | <kbd>Enter</kbd> ou duplo clique |
| | Inserir um valor | <kbd>Insert</kbd> |
| | Mover a linha para cima ou para baixo | <kbd>Alt</kbd>+<kbd>↑</kbd>; <kbd>Alt</kbd>+<kbd>↓</kbd> |
| | Copiar como JSON | <kbd>Ctrl</kbd>+<kbd>C</kbd> |
| | Apagar | <kbd>Delete</kbd> ou <kbd>Backspace</kbd> |
| | Abrir o menu de ações | Botão direito ou <kbd>Shift</kbd>+<kbd>F10</kbd> |
| | Mostrar mais itens, na linha "mais" | <kbd>Espaço</kbd> ou <kbd>Enter</kbd> |
| | Subir a seleção e limpar | <kbd>Esc</kbd> |
| | Selecionar vários | <kbd>Shift</kbd>+clique |
| | Mover a vista | arrastar, roda do mouse ou setas sem seleção |
| | Zoom | <kbd>Ctrl</kbd>+roda, <kbd>Ctrl</kbd>+<kbd>+</kbd> e <kbd>Ctrl</kbd>+<kbd>-</kbd> |
| | Zoom de 100%; enquadrar tudo | <kbd>Ctrl</kbd>+<kbd>0</kbd>; <kbd>Ctrl</kbd>+<kbd>9</kbd> |
| Árvore | Recolher ou ir ao item de cima; expandir ou entrar | <kbd>←</kbd>; <kbd>→</kbd> |
| | Editar, inserir, mover, copiar e apagar | os mesmos do diagrama |
| Tabela | Passar às células vizinhas | <kbd>↑</kbd> <kbd>↓</kbd> <kbd>←</kbd> <kbd>→</kbd> |
| | Editar a célula; inserir uma linha depois | <kbd>Enter</kbd>; <kbd>Insert</kbd> |
| | Mover a linha | <kbd>Alt</kbd>+<kbd>↑</kbd>; <kbd>Alt</kbd>+<kbd>↓</kbd> |

## Como funciona por dentro

O texto é a única fonte da verdade, e o diagrama é sempre derivado dele. Uma ação no diagrama vira a troca de um trecho do texto; por isso há um só histórico e nada fora do trecho muda.

```mermaid
flowchart LR
    T["Texto<br/>(fonte única)"] -->|a cada mudança| A["Análise<br/>posições, erros e avisos"]
    A --> P["Projeção<br/>caixas, linhas e conexões"]
    P --> L["Layout<br/>tamanhos e posições"]
    L --> D["Diagrama"]
    D -->|edição| E["Troca de um trecho"]
    E --> T
```

A análise, a projeção e o layout rodam em segundo plano. Se você continua digitando, o trabalho atrasado é cancelado.

| Parte | Responsabilidade | Tecnologia |
|---|---|---|
| [`crates/core`](crates/core) | Análise, edição, projeção, layout, exportação e arquivos. Síncrona, sem dependência da interface. | Rust e API do Windows |
| [`crates/app`](crates/app) | Janela, editor de texto, desenho do diagrama e tradução. | [GPUI Kit](docs/adr/0001-interface-com-gpui-kit.md) |
| [`instalador`](instalador) | `.msi` por usuário. | WiX |

A interface é Rust nativo, sem HTML, JavaScript ou WebView. Mais detalhes, em diagramas C4, na [Arquitetura](docs/arquitetura.md) e nas [Decisões de arquitetura](docs/adr/index.md).

## Compilar

Requer Windows x64, as Build Tools do Visual Studio com o SDK do Windows e o [rustup](https://rustup.rs), que instala a versão do Rust fixada no repositório.

```sh
git clone https://github.com/edalcin/openJSONeditor.git
cd openJSONeditor
cargo run --release                    # compila e abre
cargo run --release -- dados.json      # abre um arquivo
```

As mesmas verificações da CI:

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p openjsoneditor-core
```

Os testes incluem a [JSONTestSuite](https://github.com/nst/JSONTestSuite) e testes de propriedade, que geram documentos ao acaso e conferem que uma edição não altera o resto.

<details>
<summary>Gerar o instalador</summary>

Requer também o SDK do .NET.

```sh
cargo build --locked --release
dotnet tool restore
dotnet wix build instalador/openJSONeditor.wxs -arch x64 -d Versao=0.1.0 -d Executavel=target/release/openJSONeditor.exe -o target/openJSONeditor-0.1.0.msi
```

</details>

## Roteiro

**Marco 1: Núcleo (`0.x`), em andamento**

- [x] Texto e diagrama sincronizados
- [x] Abrir e salvar com segurança
- [x] Seleção, navegação por teclado e ramos recolhíveis
- [x] Editar valores no diagrama
- [x] [Abas e arquivos recentes](https://github.com/edalcin/openJSONeditor/issues/33)
- [x] [Rascunhos e restauração da sessão](https://github.com/edalcin/openJSONeditor/issues/34)
- [x] [Editar chaves](https://github.com/edalcin/openJSONeditor/issues/36), e [inserir, mover e apagar](https://github.com/edalcin/openJSONeditor/issues/37) no diagrama
- [x] [Busca no diagrama](https://github.com/edalcin/openJSONeditor/issues/38)
- [x] [Correção de erros a pedido](https://github.com/edalcin/openJSONeditor/issues/58)
- [x] [Configurações, com escolha de tema e idioma](https://github.com/edalcin/openJSONeditor/issues/39)
- [x] [Exportação em PNG e SVG](https://github.com/edalcin/openJSONeditor/issues/40)
- [x] [Acessibilidade e lista de atalhos](https://github.com/edalcin/openJSONeditor/issues/41)
- [x] [Atualização pelo aplicativo](https://github.com/edalcin/openJSONeditor/issues/42)

**Marco 2: Paridade (`1.0.0`)**

- [x] [Ocultar campos](https://github.com/edalcin/openJSONeditor/issues/44)
- [x] [Visão em árvore](https://github.com/edalcin/openJSONeditor/issues/45)
- [x] [Visão em tabela](https://github.com/edalcin/openJSONeditor/issues/46)
- [x] [Validação com JSON Schema](https://github.com/edalcin/openJSONeditor/issues/47)
- [x] [Geração de JSON Schema](https://github.com/edalcin/openJSONeditor/issues/48)

Fora da primeira versão: outros formatos, recursos de nuvem, Linux e macOS.

## Documentação

- [Especificação da v1](docs/especificacao/index.md): como o aplicativo se comporta, por área.
- [Próximos passos](docs/proximosPassos.md): estado atual do trabalho.
- [Glossário](GLOSSARY.md): termos do projeto.
- [Índice completo](docs/index.md).

Encontrou um problema ou tem uma ideia? [Abra uma issue](https://github.com/edalcin/openJSONeditor/issues).

## Licença

Licença dupla, à sua escolha: [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).

A experiência de referência é a do [editor do ToDiagram](https://todiagram.com/editor). Este projeto é independente e não usa código, marca nem recursos gráficos dele.
