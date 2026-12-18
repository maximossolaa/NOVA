# Checklist do fundador confrontado com o repositório — 18/12/2026

Este documento pega o checklist geral enviado pelo fundador e marca cada item
contra o que **existe de fato** no repositório hoje, commit `55536fd`, branch
`prototype/rust-core`, PR #1. Onde o checklist diz "existe", ele foi verificado no
código; onde diz "falta", foi verificado que não existe.

Legenda: ✅ existe · 🟡 parcial · ⬜ não existe · 🔴 bloqueador

---

## Correções ao checklist

Três itens marcados como existentes **não existiam** e agora existem:

| Item do checklist | O que era | O que é agora |
|---|---|---|
| "Verificação de ancestralidade e altura" ✅ | Ancestralidade sim; **altura não era verificada**. `validate_block` nunca comparava `header.height` com o pai, e o store indexa por altura | Continua 🟡 — o `HeightMismatch` existe como erro classificado, mas nenhum código o emite. Ver Fase 1 |
| "Assinatura de transações" ✅ | `SignedTransaction` existia, testado, **e nunca foi ligado ao bloco**: um bloco movia saldo sem assinatura | ✅ de verdade desde `36eef3b`: `Block.transactions` é `Vec<SignedTransaction>` |
| "Nó mínimo" ✅ | Existia, mas `main.rs` valida um bloco vazio e imprime duas linhas — não está ligado a nada | Continua 🟡 |

E um item marcado como pendente **está feito**: "MultisigAuthority" (`multisig.rs`,
k-de-n). O limiar é reportado (`required()`), não imposto — um `BlockAuthority`
individual vê uma assinatura só. Isso está documentado no módulo e no teste.

---

## FASE 1 — Segurança e correções do núcleo

### Criptografia e identidade
| Item | Estado | Onde |
|---|---|---|
| Identidade Ed25519 | ✅ | `identity.rs` |
| Assinatura de transações | ✅ | `signed_transaction.rs` + ligada ao bloco em `36eef3b` |
| Assinatura de blocos | ✅ | `signed_block.rs` |
| Separação por domínio | ✅ | `hashing.rs`, `HashDomain` 1–5 |
| Identificação de rede | ✅ | `network_id` em bloco, transação e handshake |
| Revisão independente da cripto | ⬜ | Ninguém externo revisou. `SECURITY.md` não existe |
| Resistência a repetição (replay) | 🟡 | `network_id` no preâmbulo impede replay entre redes; **não há** nonce de cadeia nem janela de validade por tempo |
| Geração/armazenamento/recuperação de chaves | ⬜ | `Identity::from_secret_bytes` existe para teste; não há keystore, frase de recuperação nem criptografia em repouso |
| Pós-quântico | ⬜ | É o diferencial declarado (endereço fixo de 32 bytes permite migrar), mas não há plano de migração escrito |
| Entradas maliciosas | 🟡 | `tests/decoding_adversarial.rs`, `cbor_adversarial.rs`, proptest. Cobre decodificação, não cobre rede sob carga |

### Transações e blocos
| Item | Estado | Onde |
|---|---|---|
| Transações assinadas | ✅ | `36eef3b` |
| Hash de blocos | ✅ | `block.rs` |
| Árvore de Merkle | ✅ | `merkle.rs` (provas, domínios separados) |
| Raiz de estado | ✅ | `state_root.rs` |
| Validação de blocos | ✅ | `validation.rs` |
| Verificação de rede | ✅ | `WrongNetwork` |
| Ancestralidade | ✅ | `ParentMismatch` |
| **Altura** | 🟡 | `HeightMismatch` existe e é classificado como culpa do par, **mas nada o emite**. O check real precisa que `validate_block` receba a altura do pai |
| Revisar integralmente as regras | 🟡 | Feito em 17/12 (`REVISAO-PROFUNDA`), mas a ordem mudou em 18/12: a assinatura da transação agora é checada **antes** da assinatura do bloco |
| Ataques de duplicação | 🟡 | `relay.rs` tem conjunto de anunciados e não re-anuncia duplicata; não há teste de duplicata dentro do mesmo bloco |
| Concorrência e conflito de nonce | ⬜ | Não há concorrência no nó: um bloco por vez, sem pool de transações |
| Recuperação após interrupção | 🟡 | `store.rs` grava bloco durável antes do índice; há teste. Não há teste de matar o processo no meio |
| Formatos de protocolo definitivos | ⬜ | Existem versões de schema (`SCHEMA_VERSION`, `SIGNED_BLOCK_WIRE_VERSION`), mas são experimentais por declaração |

---

## FASE 2 — Blockchain e rede

| Item | Estado | Onde |
|---|---|---|
| Estado de contas e saldos | ✅ | `state.rs` |
| Gênese e alocação inicial | ✅ | `genesis.rs`; corpo da gênese é a alocação |
| Armazenamento persistente | ✅ | `store.rs` |
| Nó mínimo | 🟡 | `node.rs` completo; `main.rs` é fóssil |
| Protocolo P2P | ✅ | `p2p.rs` |
| Transporte TCP | ✅ | `transport.rs` |
| Relay de blocos | ✅ | `relay.rs` |
| Descoberta automática de nós | ⬜ | Só conecta a endereço digitado à mão |
| Bootstrap | ⬜ | — |
| Sincronização completa | ⬜ | `Inventory`/`GetData` existem; não há sincronização de cadeia longa |
| Recuperação de conexões | ⬜ | — |
| Proteção contra DoS | 🟡 | Limites por par e orçamento de blocos; sem rate limiting global |
| Monitoramento | ⬜ | — |
| Testes com muitos nós | ⬜ | Testes usam sockets reais, um par por vez |
| Testnet pública | ⬜ | — |

### Consenso — 🔴 tudo pendente
Nada de Gasper está implementado: sem sorteio, sem LMD-GHOST, sem FFG, sem stake,
sem slashing, sem épocas. O que existe é o **encaixe** (`BlockAuthority`) e a
direção aprovada em `DECISIONS.md`.

**Isso é o bloqueador real.** Sem consenso, não há blockchain descentralizada — há
um registro assinado por um produtor que o nó aceita porque foi configurado para
aceitar.

---

## FASE 3 — Economia

| Item | Estado |
|---|---|
| Fornecimento máximo | ⬜ direção aprovada (teto), valor não |
| Curva de emissão | ⬜ direção aprovada (decrescente), fórmula não |
| Cronograma | ⬜ |
| Distribuição inicial | ⬜ fundador respondeu "com ninguém" na gênese |
| Reserva de desenvolvimento | 🟡 direção aprovada, percentual e controles não |
| Remuneração dos validadores | ⬜ |
| Remuneração por contribuições úteis | ⬜ |
| Queima | ⬜ |
| Taxas de transação | ⬜ |
| Regras contra inflação inesperada | ⬜ |
| Simulações de longo prazo | ⬜ |
| Política monetária publicada | ⬜ |

Existe **análise** (`docs/EMISSAO.md`) marcada como recomendação, não decisão.

---

## FASE 4 — Carteira NOVA

**Nada existe.** Não há código de carteira, nem interface, nem aplicativo. O que
existe no núcleo é a primitiva de que ela vai depender: identidade Ed25519,
endereço de 32 bytes, transação assinada.

A separação que você propôs — NOVA Core e NOVA Wallet como dois produtos
integrados — está correta e é a mesma que o código já sugere: o núcleo é uma
biblioteca (`nova-core`), não um aplicativo. A carteira seria um segundo crate que
usa a biblioteca.

---

## FASE 5 — Integração com outras moedas

**Nada existe.** Nem stablecoins, nem bridge, nem câmbio. A direção aprovada em
`DECISIONS.md` diz "integração opcional, NOVA continua a moeda nativa principal" —
isso está registrado, o resto não existe.

---

## FASE 6 — Taxas e pagamentos

**Nada existe.** Sem taxa, sem estimador, sem SDK, sem API para lojas.

---

## FASE 7 — Governança

| Item | Estado |
|---|---|
| Sistema de propostas NIP | 🟡 mencionado; especificação não escrita |
| Quóruns | ⬜ |
| Processo de atualização do protocolo | ⬜ |
| Mecanismos de emergência | ⬜ |
| Limites de autoridade dos mantenedores | 🟡 princípio aprovado (fundador único, sem autoridade permanente) |
| Processo público de revisão | 🟡 o próprio PR #1 é o primeiro caso |
| Tesouraria | ⬜ |
| Prestação de contas | ⬜ |
| Evitar dependência do fundador | 🟡 princípio aprovado |
| Sucessão de mantenedores | ⬜ |

---

## FASE 8 — Testes e auditorias

| Item | Estado |
|---|---|
| Inconsistências na documentação | 🟡 corrigidas em parte; o roadmap tinha seções duplicadas (dois "Etapa 5", dois "Etapa 6") |
| Todos os testes do workspace | ✅ 429, debug e release |
| Testes de propriedades | ✅ `state_properties.rs`, `decoding_properties.rs`, `cbor_properties.rs` |
| Testes adversariais | ✅ `decoding_adversarial.rs`, `cbor_adversarial.rs` |
| Testes de carga | ⬜ |
| Testes de recuperação | 🟡 só a ordem de gravação |
| Auditoria criptográfica | ⬜ |
| Auditoria do consenso | ⬜ (não há consenso para auditar) |
| Auditoria da carteira | ⬜ (não há carteira) |
| Auditoria de dependências | ⬜ `cargo audit` não está no CI |
| Testes públicos de invasão | ⬜ |
| Programa de recompensas | ⬜ |
| Relatórios publicados | ⬜ |

---

## FASE 9 — Lançamento

**Nada existe.** Sem whitepaper publicado, sem especificação de consenso, sem
testnet, sem explorador, sem parâmetros de gênese.

---

## Minha discordância com a sua ordem de prioridade

Sua prioridade diz:

> 1. Corrigir e auditar o núcleo atual
> 2. Finalizar arquitetura de rede
> 3. Implementar consenso
> 4. Definir economia e emissão

Eu inverteria **3 e 4**. Motivo concreto: a emissão não é uma escolha que se faz
depois do consenso — ela **alimenta** o consenso. A remuneração dos validadores é
o que faz alguém querer ser validador, e o valor do depósito mínimo depende da
curva de emissão. Definir o consenso primeiro e a emissão depois significa
reescrever os parâmetros de consenso quando a emissão mudar.

A ordem que eu defenderia:

1. Fechar as lacunas conhecidas do núcleo (altura, `main.rs`, `SECURITY.md`)
2. Definir emissão: teto, curva, subsídio — são números, não código
3. Implementar consenso com esses números
4. Rede (descoberta, sincronização, DoS)
5. Testnet pública
6. Carteira

A carteira vem **depois** da testnet, não antes. Uma carteira bonita sobre uma
rede que não existe é uma demonstração, não um produto. Ela faz sentido quando há
uma rede para ela falar — e nesse momento o que ela precisa do núcleo já está
estável.

---

## O que eu faria agora, concretamente

Se você quiser que eu continue, o próximo passo técnico é curto e fecha uma
lacuna real:

1. **Verificação de altura**: `validate_block` passa a receber a altura do pai e
   emite `HeightMismatch`. O erro já existe, classificado, sem emissor.
2. **`SECURITY.md`**: o modelo de ameaça do que existe hoje, e a declaração
   honesta do que ainda não está protegido.
3. **`main.rs`**: ou vira um nó de verdade que abre o store e aceita blocos, ou
   sai do repositório. Um binário que valida bloco vazio não é um nó.

Nenhum dos três é grande. Os três são verificáveis por teste.
