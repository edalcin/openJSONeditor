---
type: Roadmap
title: Próximos passos
description: Estado atual do openJSONeditor e como continuar o trabalho na próxima sessão.
---

# Próximos passos

Atualizado em 2026-12-22, ao fim da sessão que definiu acessibilidade e atalhos de teclado.

## Onde estamos

Fase de planejamento. Ainda não há código do produto. O [mapa da especificação da v1](https://github.com/edalcin/openJSONeditor/issues/1) guarda o destino, as decisões tomadas, o que falta definir e o que está fora do escopo. Os 26 tickets são sub-issues do mapa, com bloqueios nativos do GitHub.

Já decidido pelo usuário:

- **Escopo da v1:** paridade local com o ToDiagram para JSON, em dois marcos (ver "Depois do mapa").
- **Tecnologia:** Rust nativo puro, sem HTML, JavaScript ou WebView. Windows primeiro. A interface usa GPUI Kit: ver [a decisão](./adr/0001-interface-com-gpui-kit.md) e as [medições](https://github.com/edalcin/openJSONeditor/issues/11).
- **Acompanhamento:** GitHub Issues.
- **Arquivos aceitos:** comentários e vírgulas finais com aviso, sem perda ao editar; fluidez garantida até 5 MB ou 50 mil nós e teto de 50 MB. Detalhes em [Definir quais arquivos JSON o editor aceita](https://github.com/edalcin/openJSONeditor/issues/7).
- **Ciclo de vida:** janela única com abas, gravação segura por ação explícita e restauração completa ao reabrir. Detalhes em [Definir o ciclo de vida dos arquivos e das abas](https://github.com/edalcin/openJSONeditor/issues/8).
- **Projeção no Diagrama:** arrays só de objetos ligam direto aos objetos; os demais arrays viram um Nó de lista; sempre há um Nó raiz; nós grandes aparecem em Lotes; textos longos têm limite de linhas. Detalhes em [Definir como o JSON vira nós e campos](https://github.com/edalcin/openJSONeditor/issues/13).
- **Modelo do documento:** o Texto é a fonte única; o Diagrama é recalculado a cada análise e editado por troca de trechos que imitam a formatação dos vizinhos; com Erro, o Diagrama congela marcado e não aceita edição; um só desfazer por Documento; analisador próprio, sem crate. Ver [a decisão](./adr/0002-texto-como-fonte-unica.md) e [Definir o modelo do documento e a sincronização](https://github.com/edalcin/openJSONeditor/issues/12).
- **Nome, idioma e licença:** o produto se chama openJSONeditor, com essa grafia em todo lugar; interface em português e inglês desde a v1, seguindo o idioma do Windows (inglês nos demais), com opção para trocar; licença MIT OR Apache-2.0, e dependências com copyleft forte ficam de fora. Detalhes em [Definir nome, idioma da interface e licença](https://github.com/edalcin/openJSONeditor/issues/9).
- **Layout e visual do Diagrama:** colunas com o pai no topo e Conexões ortogonais com tronco comum; Nós de até 320 px em Consolas 13 px, com 3 linhas por campo; Lotes de 100 campos e de 100 Nós; cor do cabeçalho pelo nome da chave, em 8 cores; cores dos valores iguais às do Texto; a vista fica presa ao Nó da ação; ao abrir, enquadra com zoom entre 75% e 100%. Detalhes em [Prototipar o layout e o visual do diagrama](https://github.com/edalcin/openJSONeditor/issues/14); protótipo no branch descartável `prototype/layout-diagrama`.
- **Interações de edição no Diagrama:** clique seleciona e esmaece só os ramos sem relação; o cursor no Texto leva a vista ao Nó; barra flutuante e menu do botão direito; edição no lugar com duplo clique, `F2` ou `Enter`, mantendo o tipo; troca de tipo e apagar com aviso e Desfazer; inserção provisória até confirmar; chave repetida recusada; mover só dentro do Nó; copiar sem colar; caminho em JSONPath normalizado; `Shift+clique` só para apagar vários; navegação por setas com dicas. Tudo no marco 1. Detalhes em [Definir as interações de edição no diagrama](https://github.com/edalcin/openJSONeditor/issues/15).
- **JSON Schema (marco 2):** validar, gerar schema e resolver `$ref`; dados de exemplo fora da v1. O schema é um arquivo ou uma aba, associado no perfil; `$schema` local associa sozinho e a associação manual prevalece; nunca acessa a rede; `$ref` local usa o texto das abas; drafts 4 a 2020-12. As Violações aparecem no Texto, no Diagrama e numa lista, sem bloquear a edição; com Erro, a validação entra em pausa. Crate `jsonschema` sem HTTP, com versão fixada. Detalhes em [Definir o escopo do JSON Schema na v1](https://github.com/edalcin/openJSONeditor/issues/16).
- **Distribuição no Windows:** só `.msi`, instalado só para o usuário, em `%LocalAppData%\Programs`, sem pedir administrador; Windows 10 1903+ e 11, só x64, com DirectX 11; sem assinatura na v1, com candidatura à SignPath em paralelo; o atualizador confere o SHA-256 contra o `digest` da API do GitHub e aplica com "Reiniciar e atualizar" (`msiexec` passivo, reabre com as abas); o `.msi` registra o aplicativo só como candidato a `.json`; CI com build, testes, `clippy` e `cargo-deny` a cada push e Release estável a cada tag `vX.Y.Z`; WiX v6 com o `.wxs` no repositório; a desinstalação mantém os dados do perfil; atalho só no menu Iniciar. Detalhes em [Definir a distribuição no Windows](https://github.com/edalcin/openJSONeditor/issues/17).
- **Exportação PNG/SVG (marco 1):** o Diagrama inteiro como está, com ramos recolhidos e só os Lotes abertos, sem Seleção, busca nem Violações; com Erro, exporta o Diagrama congelado depois de um Aviso; tema atual com fundo sólido, ou transparente por opção; PNG em 1x, 2x ou 3x (2x por padrão), com limite de 32 767 px por lado ou 100 MP e escala reduzida sozinha; SVG por código próprio, com `<text>` e `textLength`, e PNG gerado dele pelo `resvg`; comando "Exportar imagem…" (`Ctrl+Shift+E`) com "Salvar…" e "Copiar"; em segundo plano, com "Cancelar". Detalhes em [Definir a exportação do diagrama em PNG e SVG](https://github.com/edalcin/openJSONeditor/issues/18).
- **Configurações (marco 1):** diálogo modal (`Ctrl+,`), uma página com as seções Geral, Edição, Sistema e Dados, e mudanças valendo na hora; "Abrir" e "Salvar como" começam na pasta do arquivo da aba, depois na última pasta usada, depois na pasta padrão (Documentos); idioma e tema com "Seguir o Windows" por padrão, trocados na hora; atualização só a pedido, com "Atualizar agora" que baixa, confere e reinicia; com a restauração desligada, atualizar pergunta como ao fechar; "Limpar dados locais" e "Restaurar padrões" separados; o arquivo de preferências vale ao ser salvo. Detalhes em [Definir a área de configurações](https://github.com/edalcin/openJSONeditor/issues/19).
- **Opção Sobre (marco 1):** último item do menu principal, "Sobre o openJSONeditor", abre um diálogo modal; versão vinda do `Cargo.toml`, com a CI recusando tag divergente e `X.Y.Z-dev (SHA)` fora de tag; data da compilação, em UTC, por extenso no idioma da interface; licença numa linha e "Licenças de terceiros" geradas pelo `cargo-about` na CI e embutidas no executável; "Copiar informações" com versão, data em ISO, Windows e idioma; "Procurar atualizações…" leva a Configurações → Sistema. Detalhes em [Definir a opção Sobre](https://github.com/edalcin/openJSONeditor/issues/20).
- **Visões Fields, árvore e tabela (marco 2):** ocultar Campos vale pelo nome da chave em todo o Documento, guardado por arquivo no perfil, com contagem no botão e linha "N Campos ocultos" no Nó (também na imagem exportada); painel não modal que aplica na hora. Visões combináveis como no ToDiagram (só o Diagrama por padrão), arranjo guardado por arquivo, uma Seleção compartilhada. Com Erro, o congelamento bloqueia só a edição: Fields, Recolher, navegação e cópia seguem livres. A Árvore tem as ações de edição do Diagrama, mostra os Campos ocultos, recolhe por conta própria e rola sem Lotes. A Tabela segue a Seleção, aceita só arrays de objetos, sem limite de linhas, edita células e linhas, distingue chave ausente de `null` e não ordena. Detalhes em [Definir as visões Fields, árvore e tabela](https://github.com/edalcin/openJSONeditor/issues/21).
- **Busca (marco 1):** duas buscas, conforme o foco (`Ctrl+F`). A do Texto é a embutida no GPUI Kit, com substituir (`Ctrl+H`), sem expressão regular e sem igualar maiúsculas acentuadas. A do Diagrama acha trechos em chaves e valores, sem diferenciar maiúsculas nem acentos, ou caminhos começados por `$`, com ponto, colchetes, curinga e `..`; mostra lista com contagem, marca quantos resultados há em ramos recolhidos e Lotes fechados e, ao ir até um resultado, abre só o caminho até ele e o seleciona, sem esmaecer. Com Erro, procura no Diagrama congelado e leva o Texto junto. Detalhes em [Definir a busca](https://github.com/edalcin/openJSONeditor/issues/22).
- **Temas (marco 1):** só Claro e Escuro; temas personalizados ficam fora da v1. A interface usa as cores padrão do GPUI Kit; o Diagrama e as chaves e valores do Texto usam as cores do protótipo aprovado, iguais nos dois lados. Consolas fixa; o tamanho da letra do Texto é uma preferência em Configurações → Edição, de 10 a 24 px, com padrão de 13 px. Detalhes, com a tabela de cores, em [Definir os temas](https://github.com/edalcin/openJSONeditor/issues/23).
- **Arquitetura:** duas crates: `core`, sem gpui, com a lógica e o acesso a disco, rede e Windows, e `app`, com a interface. A `core` só tem funções síncronas, rodadas pelo executor do gpui, com uma análise por vez em cada Documento. O desfazer é o do editor do GPUI Kit; o atualizador usa WinHTTP; log local de até 1 MB, sem conteúdo nem caminhos, com "Abrir registro de falhas" em Configurações → Dados e apagado por "Limpar dados locais". Ver [Arquitetura da v1](./arquitetura.md) e [Definir a arquitetura](https://github.com/edalcin/openJSONeditor/issues/24).
- **Desempenho e testes:** os números são metas de projeto, sem benchmarks: até 1,5 GB de memória com 50 MB só no Texto, e validação por JSON Schema em até 500 ms com 5 MB e 3 s com 50 MB. Acima de 5 MB, ela roda ao abrir e após 1 s sem digitar. Testes automáticos só na `core`, a cada push, com exemplos, JSONTestSuite e testes de propriedade. O agente confere o ciclo de desfazer no aplicativo no início da implementação e antes de cada versão. Detalhes em [Definir desempenho e testes](https://github.com/edalcin/openJSONeditor/issues/25).
- **Acessibilidade e atalhos (marco 1):** o leitor de tela lê a interface, o Texto e o item selecionado do Diagrama, mas não o Diagrama inteiro; acima de 1 MB, só o trecho do Texto perto do cursor. `F6` alterna entre áreas, com foco visível. Temas de contraste e "Tamanho do texto" do Windows não são tratados. O cinza esmaecido passa a `#8b919c` no Claro e `#6b7280` no Escuro. Atalhos fixos, listados no aplicativo com `F1`; `Ctrl` com `+`, `-` e `0` age no Texto ou no Diagrama, conforme o foco. Lista completa em [Definir acessibilidade e atalhos de teclado](https://github.com/edalcin/openJSONeditor/issues/26).
- **Editor de texto:** o do GPUI Kit. Escrever um próprio, com egui, é o plano B.
- **Leitor de tela:** testado só pela UI Automation, numa janela mínima com GPUI Kit. A fala do Narrator e do NVDA e o Diagrama real ainda não foram testados.
- **Tamanho:** executável final da v1 até 30 MB. O número de crates é acompanhado, sem teto. Passar do limite reabre a discussão.
- **Testes do usuário:** o agente executa os protótipos. O usuário avalia a versão final, instalada por `.msi`.
- **Risco aceito:** a fluidez não foi medida em um computador comum, e só a avaliação do usuário vai conferi-la. Se a versão instalada falhar nisso, a escolha da biblioteca volta à discussão.

## Retomar aqui

Executar um ticket por sessão, com `/wayfinder https://github.com/edalcin/openJSONeditor/issues/1`. A névoa virou sete tickets (grilling), e "Not yet specified" está vazio:

- Fechados: [Definir as visões Fields, árvore e tabela](https://github.com/edalcin/openJSONeditor/issues/21), [Definir a busca](https://github.com/edalcin/openJSONeditor/issues/22), [Definir os temas](https://github.com/edalcin/openJSONeditor/issues/23), [Definir a arquitetura](https://github.com/edalcin/openJSONeditor/issues/24), [Definir desempenho e testes](https://github.com/edalcin/openJSONeditor/issues/25), [Definir acessibilidade e atalhos de teclado](https://github.com/edalcin/openJSONeditor/issues/26).
- Livre: [Montar a especificação da v1](https://github.com/edalcin/openJSONeditor/issues/27), o último ticket do mapa.

Sem ticket indicado, o `/wayfinder` pega o primeiro livre.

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

- **O ToDiagram perde dados ao editar no diagrama.** Ele reescreve o texto inteiro: some com comentários e chaves duplicadas e altera números grandes. Alterar só o trecho editado é viável em Rust. Resolvido: o Texto é a fonte única e só o trecho editado muda.
- **Parser:** nenhuma crate cobre tudo o que foi decidido sobre os arquivos aceitos. Resolvido: analisador próprio.
- **Desfazer:** resolvido: o histórico é o do próprio editor do GPUI Kit. O ciclo completo (digitar, editar pelo Diagrama, recarregar, desfazer) deve ser o primeiro teste da implementação.
- **Interface:** resolvida com GPUI Kit. Com 44 MB só no Texto, o protótipo usou 1,3 GB de memória. Resolvido: meta de até 1,5 GB com 50 MB.
- **Layout:** calcular posições não é o gargalo. Resolvido: arrays com milhares de objetos também usam Lotes, de 100 Nós.
- **JSON Schema:** validar é simples; gerar dados de exemplo não tem crate madura. Resolvido: dados de exemplo fora da v1.

## Cuidados com o ambiente

- O repositório fica em um drive de rede (`S:`), onde subagentes com `isolation: "worktree"` falham. Para trabalho paralelo, usar um clone por agente em disco local.
- Capturas de tela nunca entram no repositório.

## Depois do mapa

1. Marco 1, núcleo: texto e diagrama sincronizados, edição no diagrama, recolher, busca, abas, arquivos, tema claro/escuro e exportação PNG/SVG.
2. Marco 2, paridade: JSON Schema, ocultar campos, árvore e tabela.
