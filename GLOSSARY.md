---
type: Glossary
title: Glossário do openJSONeditor
description: Termos do domínio do openJSONeditor e os sinônimos a evitar.
tags: [glossario, dominio]
---

# openJSONeditor

Edição de um arquivo JSON como texto e como diagrama ao mesmo tempo.

## Language

**Documento**:
O conteúdo JSON aberto em uma aba, com ou sem arquivo correspondente em disco.
_Avoid_: Projeto, arquivo (quando se trata do conteúdo aberto)

**Texto**:
O **Documento** na forma escrita, exibido no painel esquerdo. É a fonte da verdade: o **Diagrama** sempre vem dele.
_Avoid_: Código, fonte

**Diagrama**:
O **Documento** na forma de **Nós** ligados por **Conexões**.
_Avoid_: Grafo, fluxograma

**Nó**:
A caixa do **Diagrama** que representa um objeto ou array do **Documento**, ou o valor da raiz, com uma linha para cada **Campo**.
_Avoid_: Card, bloco

**Nó raiz**:
O **Nó** que representa o topo do **Documento**, com o nome do arquivo no cabeçalho. Existe sempre, mesmo com o **Documento** vazio de campos.
_Avoid_: Nó principal

**Nó de lista**:
O **Nó** que representa um array que não contém só objetos, com um **Campo** por item, identificado pelo índice.
_Avoid_: Nó de array, lista

**Campo**:
Uma linha de um **Nó**: um par de chave e valor de um objeto, ou um índice e valor de um **Nó de lista**.
_Avoid_: Propriedade, atributo

**Conexão**:
A linha que liga um **Campo** com objeto ou array aos **Nós** que ele contém.
_Avoid_: Aresta, seta

**Lote**:
Parte exibida de cada vez de algo grande demais para o **Diagrama**: os **Campos** de um **Nó** com milhares de linhas, ou os **Nós** de um array com milhares de objetos. O restante fica atrás de uma linha, ou de um **Nó**, que mostra o próximo **Lote**.
_Avoid_: Página

**Seleção**:
O **Nó** ou o **Campo** escolhido no **Diagrama**, alvo das ações de edição. Pode reunir vários itens apenas para apagar.
_Avoid_: Foco, destaque

**Recolher**:
Ocultar do **Diagrama** tudo o que parte de um **Campo**, sem alterar o **Documento**.
_Avoid_: Fechar, minimizar

**Erro**:
Problema de sintaxe que torna o **Documento** inválido. Um **Texto** vazio, ou só com espaços e comentários, não é **Erro**.
_Avoid_: Falha

**Aviso**:
Sinal de algo válido no **Documento** que outros programas podem rejeitar ou interpretar de outra forma, como um comentário ou uma chave duplicada.
_Avoid_: Alerta, erro

**Violação**:
Ponto em que um **Documento** sem **Erro** não cumpre o JSON Schema associado a ele. Não invalida o **Documento** nem impede a edição.
_Avoid_: Erro de schema, falha de validação

**Rascunho**:
Cópia das alterações não salvas de um **Documento**, guardada pelo aplicativo para restaurá-las ao reabrir.
_Avoid_: Backup, cópia de segurança
