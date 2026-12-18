# NOVA — projeto público de infraestrutura monetária

**Status:** projeto em pesquisa e especificação.  
**Fundador inicial:** um único fundador.  
**Modelo de desenvolvimento pretendido:** público, aberto e comunitário desde o início.

A NOVA é uma iniciativa de pesquisa e desenvolvimento de uma infraestrutura monetária/criptoeconômica de ambição global. O objetivo é investigar uma arquitetura própria, segura, verificável, modular e capaz de evoluir sem depender de seu fundador ou de uma organização central.

> A NOVA não está sendo apresentada como uma rede pronta, auditada ou segura para uso financeiro. Este repositório registra a visão, o processo de pesquisa e o desenvolvimento público. Nenhum ativo deve ser enviado a endereços ou contratos associados a versões experimentais.

## Princípios de trabalho

- **Código aberto:** código, documentação, propostas e histórico de alterações públicos.
- **Desenvolvimento comunitário:** contribuições externas desde o início.
- **Não dependência do fundador:** a continuidade do projeto não deve exigir autorização, presença ou chaves especiais do fundador.
- **Sem controle unilateral:** nenhuma pessoa, empresa ou grande detentor deve poder controlar sozinho a rede.
- **Segurança antes do lançamento:** pesquisa, testes, revisão independente e auditorias antes de qualquer rede principal.
- **Transparência intelectual:** decisões aprovadas, hipóteses e pendências são identificadas separadamente.
- **Tecnologia verificável:** preferir componentes documentados, implementações testáveis e análise de trade-offs.

## Estado atual

### Direções aprovadas
- Ambição global e visão de múltiplas funções para o ecossistema.
- Filosofia econômica como elemento central do protocolo.
- Emissão decrescente como direção monetária.
- Destinação voltada ao desenvolvimento do ecossistema como direção de distribuição.
- Privacidade opcional.
- Arquitetura híbrida como direção de pesquisa.
- Integração opcional com stablecoins, mantendo NOVA como moeda nativa principal.
- Projeto público e aberto desde o início; fundador inicial único, sem pressupor controle permanente.
- Governança de desenvolvimento em modelo híbrido: revisão técnica por mantenedores e deliberação comunitária para mudanças relevantes do protocolo. O processo vinculante ainda está em elaboração.
- Diferencial, direção aprovada em 17/12/2026: **registro que sobrevive e que se prova** — endereço e saldo que não quebram quando o esquema de assinatura muda, e registro que terceiros podem auditar sem confiar em custodiante. Ver [`docs/DIFERENCIAL-ESCOLHIDO.md`](docs/DIFERENCIAL-ESCOLHIDO.md). Formulação e escopo pendentes.
- Consenso, aprovado em 17/12/2026: base Gasper (sorteio ponderado pelo stake, LMD-GHOST, finalidade Casper FFG com 2/3, slashing), com elegibilidade combinando depósito econômico e desempenho medido (Modelo C). Peso de voto estritamente linear ao stake, **sem teto de poder por operador**. Parâmetros pendentes.

### Preferências e propostas ainda não especificadas
- Barreira adaptativa para validadores é a preferência atual do fundador, mas seus critérios não foram aprovados.
- Recompensas proporcionais à contribuição útil são uma direção desejada; métricas e fórmulas estão pendentes.
- Programas separados de benefícios por participação econômica e por contribuição real estão em estudo.
- Benefícios econômicos não devem comprar controle ilimitado de consenso ou governança.
- Participantes podem apresentar sugestões e aconselhamento; isso não equivale a autoridade para impor decisões.

### O que existe em código (núcleo Rust)

O repositório faz mais do que este README dizia até 17/12/2026. Em
[`crates/nova-core`](crates/nova-core) existem, com 429 testes na biblioteca e nos testes de
integração, `fmt` e `clippy -D warnings` limpos:

- **Formato de bloco** com hash real, árvore de Merkle no corpo, `state_root` comprometendo
  o estado resultante e assinatura Ed25519 com rede no domínio.
- **Transações assinadas dentro do bloco**: cada transferência carrega a chave e a assinatura
  de quem a faz, e a folha de Merkle compromete-se a essa assinatura. Um bloco não é bem
  formado se uma transferência nele não for assinada pela conta que ela debita. A gênese é a
  única exceção: seu corpo é a alocação inicial e tem domínio de assinatura próprio.
- **Estado de contas** (saldo e nonce), aplicação atômica por bloco, compromisso
  determinístico do estado.
- **Gênese que carrega a alocação inicial**: o nó reconstrói a cadeia e o estado a partir do
  próprio store, sem que ninguém lhe diga qual é o estado.
- **Armazenamento persistente** com ordem de gravação à prova de queda (bloco durável antes
  do índice).
- **Validação em ordem de custo** e nó mínimo que aceita, grava e recusa.
- **P2P experimental**: mensagens com handshake que recusa outra rede na primeira mensagem,
  limites por par, transporte TCP, e um relay que só repassa o que este nó aceitou.

**O que não existe:** consenso (sem escolha de cadeia, sem finalidade, sem stake),
descoberta de pares, taxas, emissão.

> **Lacuna fechada em 18/12/2026.** Até 17/12 as transações dentro de um bloco não eram
> assinadas, e quem produzia o bloco podia mover qualquer saldo sem que o dono assinasse
> nada. A lacuna foi encontrada por sonda em
> [`docs/REVISAO-PROFUNDA-2026-12-17b.md`](docs/REVISAO-PROFUNDA-2026-12-17b.md) §2 e
> corrigida em `36eef3b`. Registro em [`docs/DECISIONS.md`](docs/DECISIONS.md).

### Pendências técnicas importantes
- Mecanismo concreto de consenso híbrido e finalidade.
- Política monetária completa e parâmetros de emissão.
- Distribuição inicial e regras da reserva de desenvolvimento.
- Modelo de validadores, staking, delegação, recompensas e penalidades.
- Governança vinculante de atualizações, NIPs, quóruns e processo de emergência.
- Arquitetura de privacidade.
- Escalabilidade, taxas e desempenho.
- Stack de implementação e criptografia pós-quântica.
- Modelo de integração com stablecoins.
- Plano de lançamento, auditoria e aspectos jurídicos.

Consulte [`docs/DECISIONS.md`](docs/DECISIONS.md) para o registro de status, [`docs/GOVERNANCE-DRAFT.md`](docs/GOVERNANCE-DRAFT.md) para o modelo de governança em elaboração e [`docs/ROADMAP.md`](docs/ROADMAP.md) para as etapas de trabalho.

## Licenciamento

- **Código-fonte:** licenciado sob a Apache License 2.0. Consulte [`LICENSE`](LICENSE).
- **Documentação:** licenciada separadamente sob Creative Commons Attribution 4.0 International (CC BY 4.0). Consulte [`LICENSE-DOCS`](LICENSE-DOCS).

## Como colaborar

Leia [`CONTRIBUTING.md`](CONTRIBUTING.md) e [`DCO.md`](DCO.md). O modelo de revisão e deliberação está descrito em [`docs/GOVERNANCE-DRAFT.md`](docs/GOVERNANCE-DRAFT.md). No início, contribuições prioritárias são pesquisa, revisão crítica, documentação, análise de ameaças e protótipos isolados. Não aceite como oficial nenhum token, contrato, endereço ou software que não tenha sido publicado e verificado pelos canais oficiais do projeto.

## Aviso

Este repositório não é oferta de investimento, recomendação financeira, whitepaper final ou promessa de retorno. A NOVA ainda está em fase de pesquisa e especificação. Recursos experimentais não devem custodiar fundos reais.
