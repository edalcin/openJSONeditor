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

**Visão**:
Uma forma de exibir o **Documento** ao lado do **Texto**: **Diagrama**, **Árvore** ou **Tabela**. Várias podem ficar ligadas ao mesmo tempo.
_Avoid_: Modo, painel

**Diagrama**:
A **Visão** do **Documento** na forma de **Nós** ligados por **Conexões**.
_Avoid_: Grafo, fluxograma

**Árvore**:
A **Visão** do **Documento** como lista de linhas recuadas, uma por **Campo**, que se expandem e recolhem.
_Avoid_: Outline, hierarquia

**Tabela**:
A **Visão** de um array de objetos com uma linha por objeto e uma coluna por chave.
_Avoid_: Grade, planilha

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
Esconder de uma **Visão** tudo o que parte de um **Campo**, sem alterar o **Documento**. Cada **Visão** recolhe por conta própria.
_Avoid_: Fechar, minimizar

**Campo oculto**:
**Campo** que o **Diagrama** deixa de mostrar, junto com tudo o que parte dele, porque o usuário escolheu esconder o nome da sua chave. Vale para todas as chaves com esse nome no **Documento** e não o altera.
_Avoid_: Campo filtrado, campo escondido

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
