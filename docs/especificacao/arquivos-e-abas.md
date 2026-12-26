---
type: Specification
title: Arquivos e abas
description: Abrir, salvar com segurança, reagir a mudanças no disco, fechar, restaurar e guardar dados do aplicativo.
tags: [especificacao, marco-1, arquivos]
---

# Arquivos e abas

## Abrir

- Janela única com abas e uma só instância por usuário. Abrir pelo Explorer ou pela linha de comando cria uma aba na janela existente. Se o arquivo já estiver aberto, sua aba é ativada.
- Formas de abrir:
  - menu e `Ctrl+O`, com seleção de vários arquivos;
  - arrastar e soltar um ou mais arquivos, um por aba;
  - linha de comando com um ou mais caminhos;
  - lista dos 10 recentes, que pode ser limpa;
  - aba nova (`Ctrl+N`), para colar ou digitar.
- Há sempre ao menos uma aba. Fechar a última deixa um **Documento** novo no lugar, e abrir um arquivo com um Documento novo e sem alterações na aba ativa ocupa essa aba.
- **JSON Lines:** ao abrir um arquivo com um JSON completo por linha, o aplicativo diz qual é o formato, que ele só abre como Texto, com Erro e sem Diagrama, e oferece "Abrir" e "Cancelar". Cancelar não muda as abas e segue para os outros arquivos pedidos. O formato é reconhecido pelo conteúdo: as duas primeiras linhas com algo escrito são, cada uma, um objeto ou array inteiro. As abas que voltam da última sessão e as recargas do disco não perguntam.
- "Abrir" e "Salvar como" começam na pasta do arquivo da aba ativa. Se a aba não tem arquivo, na última pasta usada, inclusive em sessões anteriores. Se nunca houve, na [pasta padrão](./configuracoes.md#pasta-padrão).

## Salvar

- Sempre por ação explícita: "Salvar", "Salvar como" e "Salvar tudo". O aplicativo nunca grava sozinho no arquivo do usuário.
- **Documento** com **Erro** é salvo sem interromper; a barra de estado informa o Erro e leva até ele. Documento só com **Aviso** é salvo sem mensagem extra.
- **Gravação segura:** grava um temporário na mesma pasta e o troca pelo original com `ReplaceFile`, que mantém permissões e atributos. Se a troca não for possível, guarda o conteúdo na área de recuperação (`%LOCALAPPDATA%\openJSONeditor\recuperacao`) e só então grava direto. A cópia é apagada se a gravação direta der certo; se não, a mensagem diz onde ela está.
- **Somente leitura ou sem permissão:** nada é forçado. A mensagem explica e oferece "Salvar como".
- **Um arquivo, uma aba:** "Salvar como" não grava em um arquivo aberto em outra aba. A mensagem pede para fechá-la antes ou escolher outro nome.
- O Documento só deixa de constar como alterado depois da gravação confirmada.

## Alteração por outro programa

- **Aba sem alterações:** recarrega sozinha, com aviso discreto. A recarga entra no desfazer. Acima de 50 MB, no Texto ou no arquivo, vale a faixa, para que nada pesado aconteça sem pedido.
- **Aba com alterações:** uma faixa oferece "Recarregar" ou "Manter a minha versão". Quem mantém fica com a aba marcada como alterada, e salvar ainda pergunta.
- Só conta como mudança outro conteúdo: regravar os mesmos bytes não avisa. Se o arquivo passa a ter o mesmo conteúdo da aba, ela deixa de constar como alterada. Um arquivo que não pode mais ser lido como Texto também mostra a faixa.
- **Antes de salvar,** o disco é conferido outra vez. Se o arquivo mudou, o aplicativo pergunta antes de sobrescrever: "Cancelar", "Salvar por cima" ou "Salvar como…".
- **Arquivo apagado ou movido:** a aba continua aberta, com "(não encontrado)" no nome e marcada como alterada, porque o Texto só existe nela. Salvar recria o arquivo. Se ele voltar igual, as marcas somem.
- A verificação ocorre por aviso do Windows e quando a janela recebe o foco, porque pastas de rede nem sempre avisam.

## Fechar e restaurar

- Fechar o aplicativo não pergunta nada. Ao abrir, voltam todas as abas, com alterações não salvas, Documentos sem arquivo e a vista que o **Diagrama** tinha. O mesmo vale após falha.
- **Rascunhos** são gravados até 2 segundos após a última alteração, fora da thread da interface, só para Documentos com alterações não salvas. São apagados ao salvar ou descartar.
- **Acima de 50 MB,** o Rascunho é gravado no máximo uma vez a cada 30 segundos, e sempre ao fechar, porque cada um copia o Texto inteiro. Uma falha pode perder esse tempo de edição.
- Fechar espera as gravações terminarem e confirma o valor em edição no Diagrama. Sair do Windows guarda os Rascunhos antes de encerrar.
- **Se um Rascunho não puder ser gravado,** como com o disco cheio, um aviso aparece, e fechar volta a perguntar pelos Documentos alterados.
- Um arquivo sem alterações que não existe mais ao reabrir não volta, e um aviso diz o nome dele.
- Fechar uma aba alterada pergunta: "Salvar", "Descartar" ou "Cancelar".
- Se o arquivo mudou no disco entre as sessões, vale a faixa de "Alteração por outro programa".
- **Com a restauração desligada,** fechar o aplicativo pergunta pelos Documentos alterados, e nenhum Rascunho é gravado, nem para recuperar após falha. Rascunhos que já existiam ainda são abertos, para não perder trabalho. Vale na hora, no diálogo de [Configurações](./configuracoes.md#configurações). Um Rascunho que já existia ao desligar não é mais atualizado.

## Dados do aplicativo

- Preferências em `%APPDATA%`. Recentes, sessão, Rascunhos e log em `%LOCALAPPDATA%`.
- As preferências são um arquivo JSON legível, que o próprio aplicativo abre para editar.
- Rascunhos podem conter dados sensíveis e ficam no perfil do Windows sem criptografia extra. Risco aceito.
- Regras do log em [Arquitetura](../arquitetura.md#integração-com-o-windows).

## Histórico

Tickets: [ciclo de vida dos arquivos](https://github.com/edalcin/openJSONeditor/issues/8), [configurações](https://github.com/edalcin/openJSONeditor/issues/19), [Rascunhos e arquivos grandes](https://github.com/edalcin/openJSONeditor/issues/34).
