---
type: Specification
title: Configurações, idioma, temas e Sobre
description: Diálogo de configurações, pasta padrão, idioma, cores dos temas, atualização pelo aplicativo, dados locais e diálogo Sobre.
tags: [especificacao, marco-1, configuracoes, temas]
---

# Configurações, idioma, temas e Sobre

## Configurações

Diálogo modal, aberto pelo menu principal ("Configurações…") e por `Ctrl+,`. Página única rolável. Cada mudança vale na hora; o diálogo tem só "Fechar".

| Seção | Itens |
|---|---|
| Geral | Idioma, tema e pasta padrão |
| Edição | Restauração de abas (ligada por padrão); **Visões** seguem o cursor do **Texto** (ligada por padrão); cor do cabeçalho dos **Nós** pelo nome da chave (ligada por padrão); tamanho da letra do Texto |
| Sistema | "Tornar padrão para .json"; versão instalada e "Procurar atualizações" |
| Dados | "Abrir arquivo de preferências", "Abrir registro de falhas", "Limpar dados locais" e "Restaurar padrões" |

### Pasta padrão

É a Documentos, trocável por "Escolher pasta…" e "Usar a pasta padrão". Se a pasta escolhida deixar de existir, vale Documentos, sem aviso. Quando ela é usada: [Abrir](./arquivos-e-abas.md#abrir).

### Tornar padrão para .json

Abre a página de aplicativos padrão do Windows já no openJSONeditor, e o usuário escolhe ali. O instalador só registra o aplicativo como [candidato](./distribuicao.md#instalador).

### Dados

- **"Limpar dados locais"** apaga recentes, escolhas da [exportação](./exportacao.md), [Campos ocultos](./visoes.md#fields), arranjo das [Visões](./visoes.md#visões) e [schema associado](./json-schema.md#associação) de cada arquivo, sessão de abas, **Rascunhos** e log, depois de uma confirmação. Ela avisa que as alterações não salvas abertas deixam de ser recuperáveis após falha até a próxima edição. As preferências ficam. Fechar o aplicativo ainda guarda as abas e as alterações, se a restauração está ligada.
- **"Abrir registro de falhas"** abre o log no programa padrão de `.txt`. Sem falhas registradas, uma mensagem informa isso.
- **"Restaurar padrões"** volta as preferências ao padrão, com confirmação.
- **Arquivo de preferências:** `preferencias.json`, com os itens abaixo. Pode ter comentários. Edições feitas à mão valem ao salvar a aba. Item inválido ou desconhecido mantém o valor em uso e gera um **Aviso** no trecho. Mudanças pelo diálogo com a aba aberta seguem a regra de [alteração por outro programa](./arquivos-e-abas.md#alteração-por-outro-programa). Se o aplicativo iniciar com o arquivo inválido, valem os padrões, com aviso, e o arquivo é mantido. Mudanças pelo diálogo só trocam os valores que são outros: comentários e itens desconhecidos ficam.

| Item | Valores |
|---|---|
| `idioma` | `"windows"`, `"pt-BR"` ou `"en"` |
| `tema` | `"windows"`, `"claro"` ou `"escuro"` |
| `pastaPadrao` | Caminho, ou `null` para Documentos |
| `restaurarAbas`, `vistaSegueCursor`, `coresPorChave` | `true` ou `false` |
| `tamanhoDaLetra` | Inteiro de 10 a 24 |

Um item ausente vale o padrão.

## Idioma

- "Seguir o Windows" (padrão), "Português" ou "English". Muda na hora, sem reiniciar. Seguindo o Windows, outros idiomas usam inglês, e a mudança do sistema vale ao voltar para a janela.
- Os textos da interface ficam em arquivos de tradução, nunca no código.

## Temas

- Só **Claro** e **Escuro**. A escolha é "Seguir o Windows" (padrão), "Claro" ou "Escuro", e muda na hora. Seguindo o Windows, acompanha a troca de modo com o aplicativo aberto.
- Menus, botões, diálogos, painéis e fundo do editor usam as cores padrão do GPUI Kit.
- O conteúdo do JSON usa as cores abaixo. As de chaves e valores são as mesmas no Texto e no Diagrama.

| Elemento | Claro | Escuro |
|---|---|---|
| Chave | `#7e22ce` | `#c4a7f5` |
| Texto | `#2e7d32` | `#98c379` |
| Número | `#1d4ed8` | `#6cb6ff` |
| Booleano | `#c2410c` | `#f08d73` |
| `null` | `#6b7280` | `#8b919c` |
| Fundo do Nó | `#ffffff` | `#24262c` |
| Borda do Nó | `#d4d7dd` | `#3b3e47` |
| Cabeçalho do Nó raiz | `#f1f2f4` | `#2f323a` |
| Texto do cabeçalho | `#1f2328` | `#e5e7eb` |
| Resumo | `#6b7280` | `#9aa1ad` |
| Esmaecido | `#8b919c` | `#6b7280` |
| Conexão | `#a3a9b3` | `#5f6672` |
| Destaque | `#1d4ed8` | `#6cb6ff` |

Cabeçalhos por nome da chave, na ordem de aparição:

- **Claro:** `#dbeafe`, `#dcfce7`, `#fef3c7`, `#fce7f3`, `#e0e7ff`, `#ccfbf1`, `#ffedd5`, `#f3e8ff`
- **Escuro:** `#1e3a5f`, `#1f4d33`, `#574515`, `#5b2140`, `#312e81`, `#134e4a`, `#5c3310`, `#4a2a6b`

### Fonte

- Consolas no Texto e no Diagrama, sem opção de troca.
- Tamanho da letra do Texto de 10 a 24 px, com padrão de 13 px. O Diagrama usa o próprio zoom.

## Atualização pelo aplicativo

- **Só a pedido.** O aplicativo nunca consulta o GitHub sozinho.
- "Procurar atualizações" consulta o Release estável mais recente. Sem versão nova: "Você já tem a versão mais recente". Um [build fora de tag](#sobre) aceita a versão do mesmo número.
- Com versão nova, mostra só o número dela, sem as notas do Release, e "Atualizar agora", que baixa o `.msi` com progresso e "Cancelar", [confere a integridade](./distribuicao.md#integridade-da-atualização) e segue para "Reiniciar e atualizar".
- Falha (sem rede, `digest` ausente, SHA-256 diferente) mostra a causa, e nada é instalado.
- **Restauração de abas ligada:** guarda os Rascunhos, fecha, roda o `msiexec` só com o progresso, e o instalador reabre o aplicativo com as abas.
- **Restauração desligada:** lista os **Documentos** alterados com "Salvar tudo", "Descartar" e "Cancelar"; "Cancelar" desiste da atualização. Depois reabre como um início normal. Nenhum Rascunho é gravado.
- **Instalação que falha:** o Windows mostra a causa, e a versão que já estava instalada reabre.

## Sobre

Último item do menu principal, "Sobre o openJSONeditor". Abre um diálogo modal pequeno, sem atalho. De cima para baixo:

1. "openJSONeditor";
2. versão;
3. "Criado por Eduardo Dalcin";
4. data da compilação, em UTC, por extenso no idioma da interface ("Build de 21 de dezembro de 2026");
5. link para o repositório, aberto no navegador padrão;
6. "Licença: MIT OR Apache-2.0";
7. botões "Licenças de terceiros", "Copiar informações", "Procurar atualizações…" e "Fechar".

- **Versão:** a do `Cargo.toml`. Build fora de tag mostra `X.Y.Z-dev (<SHA curto>)`, que o semver trata como anterior a `X.Y.Z`.
- **Licenças de terceiros:** texto rolável, só leitura, gerado na CI pelo `cargo-about` e embutido no executável.
- **Copiar informações:** texto simples com nome, versão, data em ISO (`2026-12-21`), versão e build do Windows e idioma da interface. Confirma com "Copiado".
- **Procurar atualizações…** fecha o Sobre e abre Configurações na seção Sistema.

## Histórico

Tickets: [configurações](https://github.com/edalcin/openJSONeditor/issues/19), [Sobre](https://github.com/edalcin/openJSONeditor/issues/20), [temas](https://github.com/edalcin/openJSONeditor/issues/23), [idioma e licença](https://github.com/edalcin/openJSONeditor/issues/9), [projeção](https://github.com/edalcin/openJSONeditor/issues/13), [arquitetura](https://github.com/edalcin/openJSONeditor/issues/24), [acessibilidade](https://github.com/edalcin/openJSONeditor/issues/26).
