---
type: Overview
title: openJSONeditor
description: Apresentação do editor gráfico de arquivos JSON para Windows, com o que está decidido para a primeira versão.
tags: [json, editor, windows, rust]
---

# openJSONeditor

**Veja seus dados JSON ganharem forma.** O openJSONeditor transforma qualquer arquivo JSON em um diagrama vivo, lado a lado com o texto, e deixa você editar onde for mais natural: digitando ou mexendo direto nas caixas do diagrama. Estruturas que exigiam rolar centenas de linhas passam a caber em um olhar.

É um aplicativo leve para Windows, que roda no seu computador, sem conta, sem nuvem e sem enviar seus arquivos para lugar nenhum.

> **Em desenvolvimento.** Ainda não há versão publicada; cada mudança gera um [instalador de teste](#instalar-uma-versão-de-teste). Este documento resume a [especificação da primeira versão](docs/especificacao/index.md).

## Por que você vai gostar

- **Dois jeitos de ver, um só documento.** Texto e diagrama andam juntos: o que você muda em um aparece no outro na hora.
- **Seu arquivo continua seu.** Editar pelo diagrama altera só o trecho tocado e imita a formatação ao redor. Comentários, recuo, fins de linha, chaves duplicadas e números escritos à mão ficam exatamente como estavam, e um `git diff` mostra só o que você mudou.
- **Sem sustos com erros de digitação.** Enquanto o texto está incompleto, o diagrama espera, marcado como desatualizado, e aponta a linha do problema. Você pode salvar mesmo assim.
- **Um único desfazer.** Ctrl+Z volta qualquer mudança, feita no texto, no diagrama ou por outro programa que alterou o arquivo.
- **Feito para arquivos grandes.** Fluido até 5 MB ou 50 mil nós. Acima disso, até 512 MB, abre o texto para você trabalhar e gera o diagrama quando você pedir.
- **Tudo no lugar ao voltar.** Várias abas em uma janela; abas e alterações não salvas reaparecem quando você reabre o aplicativo.
- **Local e autônomo.** Nada de login, assinatura ou conexão obrigatória.
- **Em português e inglês.** Segue o idioma do Windows, com opção para trocar.

A interface será toda em Rust nativo, com [GPUI Kit](docs/adr/0001-interface-com-gpui-kit.md), sem HTML, JavaScript ou WebView. A experiência de referência é a do [editor do ToDiagram](https://todiagram.com/editor), sem usar código, marca ou recursos gráficos dele.

## Roteiro da primeira versão

1. **Núcleo:** texto e diagrama sincronizados, edição no diagrama, recolher ramos, busca, abas, abrir e salvar arquivos, tema claro/escuro e exportação PNG/SVG.
2. **Paridade:** JSON Schema, ocultar campos e visões em árvore e em tabela.

Outros formatos, recursos de nuvem, Linux e macOS estão fora da primeira versão.

## Instalar uma versão de teste

1. Em [Actions](https://github.com/edalcin/openJSONeditor/actions/workflows/ci.yml?query=branch%3Amain+is%3Asuccess), abra a execução mais recente e baixe o artefato `instalador` (é preciso estar conectado ao GitHub).
2. Extraia e execute o `.msi`. Ele instala só para você, sem pedir administrador, e substitui a versão anterior. Ao terminar, o aplicativo abre.
3. O instalador não tem assinatura digital. Se o SmartScreen avisar, escolha "Mais informações" e "Executar assim mesmo".

O openJSONeditor aparece no menu Iniciar e em "Abrir com" dos arquivos `.json`, sem virar o programa padrão. Para remover, use "Aplicativos instalados" do Windows.

## Compilar

Requer Windows x64, as Build Tools do Visual Studio com o SDK do Windows e o [rustup](https://rustup.rs), que instala a versão do Rust fixada no repositório.

```sh
cargo run --release
cargo test -p openjsoneditor-core
```

## Acompanhar o projeto

- [Próximos passos](docs/proximosPassos.md): estado atual e o que falta.
- [Especificação da v1](docs/especificacao/index.md): como o aplicativo vai se comportar.
- [Milestones](https://github.com/edalcin/openJSONeditor/milestones): o que falta implementar em cada marco.
- [Glossário](GLOSSARY.md): termos usados no projeto.
- [Índice da documentação](docs/index.md).

## Licença

Licença dupla, à sua escolha: [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).
