---
type: Specification
title: Qualidade e aceite
description: Metas de desempenho, testes automáticos, definição de pronto das fatias e avaliação do usuário por marco.
tags: [especificacao, qualidade, testes]
---

# Qualidade e aceite

## Metas de desempenho

São metas de projeto: orientam a implementação, sem benchmarks, e não barram uma versão por medição.

| Assunto | Meta |
|---|---|
| Digitar, rolar e mover o canvas, até 5 MB e 50 mil **Nós** | 60 quadros por segundo, sem travar |
| Atualização do **Diagrama** nesse limite | até 500 ms, em segundo plano |
| Memória com arquivo de 50 MB recém-aberto, só no **Texto** | até 1,5 GB, sem contar o desfazer e a validação em andamento |
| Validação por JSON Schema até 5 MB | a cada pausa curta na digitação, em até 500 ms |
| Validação de 5 a 50 MB | ao abrir e após 1 s sem digitar, em até 3 s para um schema comum, com o indicador "validando" |

## Testes

- **Automáticos, só na `core`,** a cada push: exemplos escolhidos, JSONTestSuite e testes de propriedade, sem fuzzing contínuo. Cobrem análise, edição, projeção, layout, busca, exportação, gravação segura e **Rascunhos** em pastas temporárias, atualizador contra um servidor local e, no marco 2, JSON Schema.
- Exemplo de propriedade: editar um **Campo** nunca altera nada fora do trecho trocado.
- Sem testes tautológicos nem detectores de mudança.
- **Interface sem testes automáticos:** o agente executa o aplicativo e confere. Imagens de teste nunca entram no repositório.
- **Ciclo de desfazer** (digitar, editar pelo Diagrama, recarregar do disco e desfazer tudo): conferido em execução no início da implementação e antes de cada versão.

## Quando uma fatia está pronta

1. Os critérios de aceite da issue foram conferidos, com os testes da `core` e com o aplicativo em execução.
2. A CI passou.
3. Todo texto novo está em português e inglês, os controles novos têm nome para o leitor de tela e a tela funciona nos dois temas.
4. `docs/proximosPassos.md` foi atualizado e, se um comportamento mudou, também esta especificação.

## Avaliação do usuário

- Cada fatia pronta do Núcleo sai em uma versão `0.1.x`, que o usuário instala pelo próprio aplicativo. A `1.0.0` traz a Paridade. O marco 2 só começa depois do aceite do marco 1.
- Durante a implementação, cada fatia também gera um `.msi`, que o usuário pode instalar para dar retorno, inclusive sobre desempenho. Ele não substitui o aceite do marco.
- O `.msi` do fim de cada marco vem com um roteiro de cerca de 10 passos, que está na issue de conferência final do marco, além de uso livre.
- Cada problema encontrado vira uma issue. Só seguram o aceite os que impedem o uso, causam perda de dados ou deixam o aplicativo sem fluidez.
- A fluidez em computador comum só é conferida aqui. Se falhar, a causa é investigada, e a [escolha da biblioteca de interface](../adr/0001-interface-com-gpui-kit.md) pode voltar à discussão.

## Histórico

Tickets: [desempenho e testes](https://github.com/edalcin/openJSONeditor/issues/25), [montagem da especificação](https://github.com/edalcin/openJSONeditor/issues/27).
