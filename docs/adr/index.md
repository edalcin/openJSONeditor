# Decisões de arquitetura

- [Interface com GPUI Kit](./0001-interface-com-gpui-kit.md) - Por que a v1 usa GPUI Kit sobre gpui, apesar de ser a opção mais pesada e recente.
- [Texto como fonte única, com analisador próprio](./0002-texto-como-fonte-unica.md) - Por que o Diagrama é derivado do Texto e editado por troca de trechos, com analisador e regras de edição escritos no projeto.
- [Núcleo síncrono e sem interface](./0003-nucleo-sincrono-sem-interface.md) - Por que o código se divide em duas crates e por que a que não desenha nada só tem funções síncronas.
