---
type: Specification
title: Distribuição no Windows
description: Instalador .msi por usuário, integridade da atualização, integração contínua e publicação de versões.
tags: [especificacao, marco-1, distribuicao, windows]
---

# Distribuição no Windows

## Requisitos

Windows 10 1903 ou mais novo e Windows 11, x64, com placa de vídeo DirectX 11. O Arm64 roda o `.msi` x64 por emulação, sem garantia.

## Instalador

- Cada versão publica só o `.msi`, sem executável solto.
- Instala só para o usuário atual, em `%LocalAppData%\Programs\openJSONeditor`, com registro no HKCU, sem pedir administrador.
- Cria atalho só no menu Iniciar.
- O ícone fica em `recursos/`: `icone.svg`, `icone-pequeno.svg` (16 a 24 px) e o `icone.ico` gerado deles. Ele aparece no executável, na janela, no atalho, em "Abrir com" e na lista de aplicativos.
- Não tem assistente: mostra o progresso e, ao terminar, abre o aplicativo. Executar de novo a versão instalada também o abre. No modo silencioso (`/qn`), não abre nada.
- Com o aplicativo aberto, pede para fechá-lo e nunca o fecha sozinho, porque isso descartaria alterações não salvas.
- As mensagens do instalador seguem o idioma do Windows.
- Registra o openJSONeditor só como candidato no "Abrir com" de `.json` (ProgID, OpenWithProgids e Capabilities), sem mudar o padrão.
- Atualiza a versão anterior (MajorUpgrade) e recusa instalar uma mais antiga por cima de uma mais nova.
- A desinstalação remove o registro e mantém os dados do perfil. O README diz quais pastas apagar.
- É feito com WiX v6, como `dotnet tool` na CI, com o `.wxs` no repositório.

## Integridade da atualização

- Só HTTPS, só domínios do GitHub e só o Release estável mais recente do próprio repositório. Pré-lançamentos e rascunhos são ignorados.
- O SHA-256 do `.msi` baixado é conferido contra o `digest` que a API do GitHub informa.

Fluxo na interface: [Atualização pelo aplicativo](./configuracoes.md#atualização-pelo-aplicativo).

## Assinatura

A v1 sai sem assinatura, e o README explica o aviso do SmartScreen. A candidatura à SignPath Foundation corre em paralelo, sem atrasar a v1.

## Integração contínua

GitHub Actions:

- **A cada push em `main`:** build, testes, `clippy`, `cargo-deny` (vulnerabilidades e licenças, recusando copyleft forte) e o `.msi` como artefato, sem Release.
- **A cada tag `vX.Y.Z`:** gera o `.msi` e publica um GitHub Release estável. A CI recusa uma tag diferente da versão do `Cargo.toml`.
- **Dependabot** semanal para crates e actions.

## Limite de tamanho

Executável de até 35 MB. Passar disso reabre a discussão. O limite era de 30 MB até a `0.1.2`: a fluidez pesa mais que o tamanho, e compilar todas as dependências com `opt-level = "s"` fica como reserva. Desde a `0.1.13`, isso já vale para o validador de JSON Schema, que somou 5 MB, e para bibliotecas que não participam do desenho nem da digitação (`Cargo.toml` da raiz). A `1.0.0` tem 34,97 MB. O número de crates é acompanhado, sem teto.

## Histórico

Tickets: [distribuição](https://github.com/edalcin/openJSONeditor/issues/17), [bibliotecas candidatas](https://github.com/edalcin/openJSONeditor/issues/10).
