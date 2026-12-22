---
type: ADR
title: Texto como fonte única, com analisador próprio
description: Por que o Diagrama é derivado do Texto e editado por troca de trechos, com analisador e regras de edição escritos no projeto.
tags: [adr, documento, sincronizacao, rust]
---

# Texto como fonte única, com analisador próprio

O **Texto** é a única fonte da verdade do **Documento**. A cada mudança ele é reanalisado com a posição de cada chave, valor e comentário, e o **Diagrama** é recalculado a partir disso. Cada edição no Diagrama vira a troca só do trecho afetado do Texto, imitando a formatação dos vizinhos. Assim, comentários, recuo, chaves duplicadas e números escritos à mão sobrevivem a qualquer edição, o que o ToDiagram não garante. O analisador e as regras de edição são escritos no projeto, sem crate.

## Considered Options

- **Valor interpretado como fonte, como no ToDiagram:** reescrever o Texto inteiro a cada edição no Diagrama perde comentários, chaves duplicadas e a grafia dos números, contrariando o que foi decidido sobre os arquivos aceitos.
- **Árvore sintática completa como fonte:** Texto e Diagrama editariam a árvore, e o Texto seria impresso a partir dela. Isso complica a digitação enquanto o Texto está inválido.
- **`jsonc-parser` para analisar:** sobraria pouco para a crate, porque as regras de edição seriam próprias de qualquer forma; sua árvore editável espalha um objeto escrito em uma linha.
- **`tree-sitter-json`:** rejeita `1e+5` na versão publicada, aceita JSON inválido e traz recuperação de erros, que não é necessária porque o Diagrama congela quando há **Erro**.

## Consequences

- Reanalisar tudo custa de 1 a 8 ms por MB, então a análise roda fora da linha de execução da interface, e análises atrasadas são descartadas.
- O estado que não está no Texto (Recolher, seleção, Lote aberto) é ligado a cada Nó pelo caminho no Documento, remapeado por cada edição.
- O desfazer é um histórico único de mudanças no Texto, guardado pelo próprio editor do GPUI Kit, com até 1000 passos. Toda edição entra por ele, como troca de um trecho contínuo, e ele nunca fica em somente leitura, porque isso apaga o histórico. Verificado no código da versão 1.0.0; o ciclo completo ainda precisa de teste em execução.
- Gramática, regras de edição e testes (de propriedade e o JSONTestSuite) são código nosso para manter.

Decisões em [Definir o modelo do documento e a sincronização](https://github.com/edalcin/openJSONeditor/issues/12) e pesquisa em [Pesquisar edição de JSON que preserva a formatação](https://github.com/edalcin/openJSONeditor/issues/4).
