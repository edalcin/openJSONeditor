---
type: Prototype
title: Protótipo do layout e do visual do Diagrama
description: Código descartável do ticket #14, com três variantes de layout, Conexões e cores no GPUI Kit.
---

# Protótipo do layout e do visual do Diagrama

**PROTÓTIPO DESCARTÁVEL.** Este branch nunca é mesclado. As decisões estão no ticket
[Prototipar o layout e o visual do diagrama](https://github.com/edalcin/openJSONeditor/issues/14).

## Variantes

| Variante | Posição | Conexões | Cor do campo de origem |
|---|---|---|---|
| A (escolhida) | colunas por profundidade, pai no topo | ortogonais, tronco comum, cantos arredondados | cabeçalho inteiro |
| B | x livre, pai centralizado | uma curva por filho | faixa fina no topo |
| C | colunas com contorno, pai no topo | cotovelo de canto vivo, coloridas | tarja lateral |

## Rodar

```sh
cargo run --release -- dados/ocorrencias.json --variante A
```

Opções: `--variante A|B|C`, `--tema escuro`, `--largura 320`, `--linhas 3`, `--lote 100`,
`--lote-nos 50` (0 desliga), `--zoom 1`, `--origem x,y`, `--enquadrar`, `--recolher <id>`,
`--recolher-apos <ms> <id>`, `--editar-apos <ms> <agulha>`, `--ancora <caminho>`.
O id de um Campo é o caminho dele, por exemplo `$.coordenadas_limite`.

Teclas no Diagrama: ← → trocam a variante, T troca o tema, L liga/desliga o Lote de Nós, F enquadra.

`capturar.sh` abre o protótipo, fotografa a janela e fecha; os caminhos dentro dele são da máquina
de desenvolvimento. O arquivo de 25 mil objetos usado nas medições veio do protótipo do ticket #11
e não está aqui.

## Limites conhecidos

- O analisador só serve para desenhar: não guarda posições nem se recupera de erros.
- A medida do texto supõe fonte monoespaçada.
- Os padrões de Lote no código (50 Nós) diferem do decidido (100).
