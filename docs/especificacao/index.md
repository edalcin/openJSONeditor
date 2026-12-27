# Especificação da v1

Descreve como o openJSONeditor se comporta na v1. É a **única fonte vigente** das decisões de produto: mudar um comportamento é mudar o texto aqui. Os tickets citados no fim de cada documento são histórico e guardam os motivos; se divergirem deste texto, vale este texto.

Termos em [Glossário](../../GLOSSARY.md), estrutura do código em [Arquitetura da v1](../arquitetura.md) e motivos das escolhas técnicas em [Decisões de arquitetura](../adr/index.md).

Os dois marcos estão implementados e aceitos pelo usuário: o 1 na versão `0.1.9`, e o 2 na `1.0.0`.

## Marco 1: Núcleo (versões 0.x)

- [Documento e sincronização](./documento.md) - Arquivos aceitos, limites de tamanho, análise, edição sem perda e desfazer.
- [Arquivos e abas](./arquivos-e-abas.md) - Abrir, salvar, recarregar, fechar, Rascunhos e dados do aplicativo.
- [Diagrama](./diagrama.md) - Como o JSON vira Nós e Campos, layout, visual e zoom.
- [Seleção e edição no Diagrama](./edicao-no-diagrama.md) - Seleção, edição no lugar, inserir, mover, copiar e apagar.
- [Busca](./busca.md) - Busca do Texto e busca do Diagrama.
- [Configurações, idioma, temas e Sobre](./configuracoes.md) - Preferências, cores, atualização pelo aplicativo e diálogo Sobre.
- [Exportação de imagem](./exportacao.md) - PNG e SVG do Diagrama.
- [Acessibilidade e atalhos](./acessibilidade-e-atalhos.md) - Leitor de tela, foco, contraste e lista de atalhos.
- [Distribuição no Windows](./distribuicao.md) - Instalador, atualização, CI e publicação.

## Marco 2: Paridade (versão 1.0.0)

- [Fields, Árvore e Tabela](./visoes.md) - Campos ocultos e as outras Visões do Documento.
- [JSON Schema](./json-schema.md) - Associação, validação, geração de schema e `$ref`.

## Nos dois marcos

- [Qualidade e aceite](./qualidade-e-aceite.md) - Metas de desempenho, testes, aceite das fatias e avaliação pelo usuário.

## Implementação

Cada fatia foi uma issue do GitHub, nos milestones [Marco 1 e Marco 2](https://github.com/edalcin/openJSONeditor/milestones), com critérios de aceite, bloqueios e links para as seções daqui.

## Fora da v1

- Nuvem, contas, compartilhamento, equipes, IA, MCP e API.
- Outros formatos: YAML, XML, CSV, JSON Lines, Mermaid e o formato do ToDiagram.
- Gráficos, animação, MP4 e comparação de documentos.
- Dados de exemplo gerados a partir de JSON Schema.
- Temas personalizados e personalização de atalhos.
- Linux, macOS e instalador Arm64 nativo.
- Modo portátil.

O ToDiagram é referência de comportamento e organização. Nunca usar código, marca ou recursos gráficos dele.
