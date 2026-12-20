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
O **Documento** na forma escrita, exibido no painel esquerdo.
_Avoid_: Código, fonte

**Diagrama**:
O **Documento** na forma de **Nós** ligados por **Conexões**.
_Avoid_: Grafo, fluxograma

**Nó**:
A caixa do **Diagrama** que representa um objeto do **Documento**, com uma linha para cada **Campo**.
_Avoid_: Card, bloco

**Campo**:
Um par de chave e valor exibido como linha de um **Nó**.
_Avoid_: Propriedade, atributo

**Conexão**:
A linha que liga um **Campo** com objeto ou array aos **Nós** que ele contém.
_Avoid_: Aresta, seta

**Recolher**:
Ocultar do **Diagrama** tudo o que parte de um **Campo**, sem alterar o **Documento**.
_Avoid_: Fechar, minimizar

**Erro**:
Problema de sintaxe que torna o **Documento** inválido.
_Avoid_: Falha

**Aviso**:
Sinal de algo válido no **Documento** que outros programas podem rejeitar ou interpretar de outra forma, como um comentário ou uma chave duplicada.
_Avoid_: Alerta, erro

**Rascunho**:
Cópia das alterações não salvas de um **Documento**, guardada pelo aplicativo para restaurá-las ao reabrir.
_Avoid_: Backup, cópia de segurança
