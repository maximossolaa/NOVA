# Estado do núcleo — 18/12: transações assinadas dentro do bloco

**Status: trabalho em andamento, não commitado.** 383 testes passam, 5 falham.
O código está em `crates/nova-core/src/` na branch `prototype/rust-core`, sem commit.

## O que foi feito

A revisão profunda (`docs/REVISAO-PROFUNDA-2026-12-17b.md`, §2) achou a lacuna
crítica: `Block.transactions` era `Vec<Transaction>`, sem assinatura. Um bloco podia
mover dinheiro sem o dono assinar. `SignedTransaction` existia, testado, completo —
mas nunca ligado ao bloco.

Nesta sessão ele foi ligado:

- `Block.transactions` agora é `Vec<SignedTransaction>` (`lib.rs`).
- A árvore de Merkle compromete-se à **assinatura**, não só à transferência
  (`merkle.rs`): trocar a assinatura muda a raiz.
- `Block::validate_structure` verifica cada assinatura
  (`ValidationError::UnsignedTransaction`).
- Wire CBOR: cada transação do bloco carrega `transaction`, `public_key` e
  `signature` (`serialization.rs`, `signed_block_codec.rs`, `decoding.rs`).
  Vetor fixo regenerado.
- Gênese é a exceção, e é a única: seu corpo é a **alocação inicial**, não uma
  transferência. Ganhou domínio próprio (`NOVA-GENESIS-ALLOCATION`),
  `SignedTransaction::sign_allocation` / `verify_allocation`
  (`signed_transaction.rs`). Sem isso a regra "remetente ≠ destinatário" recusaria
  a própria alocação que cria a cadeia.
- Orçamentos de recurso subiram porque o wire ficou maior: assinatura é 64 bytes,
  profundidade CBOR de 3 → 4.
- Fixtures de teste unificados em `test_support` (`address_of`, `signed_transfer`,
  `allocation`), porque endereço é **hash** da chave e não o byte semeado — foi a
  causa de várias falhas em cascata.

## O que falta (5 testes)

Todos no mesmo ponto: o **estado depois da gênese**. `accepts_a_valid_block` e
quatro testes de `validation` recebem uma gênese válida, o caminho de gênese é
tomado (`is_genesis` = true, alocação lida corretamente), e ainda assim o estado
resultante fica vazio. O valor não está onde a asserção o procura.

O próximo passo é olhar `Genesis::state()` → `State::credit` com o endereço
derivado, e confirmar qual endereço o teste compara. Não é um problema de
assinatura: as assinaturas já estão verificando (todos os testes de
`signed_block`, `serialization` e `signed_block_codec` passam).

## O que o usuário pediu e não foi feito

- Fechar o PR #1 / atualizar `main` (o PR está aberto, 60 commits, CI verde).
- Verificação de altura contra o pai (`validate_block` precisa receber a altura).
- Emissão: teto, curva, subsídio — continua recomendação, não decisão.
- Atualizar README, ROADMAP e DECISIONS com o que mudou nesta sessão.
- Peer discovery.

## Por que parou aqui

O orçamento de trabalho da sessão acabou no meio da correção dos testes. Nada foi
commitado, então nada foi publicado — o que existe está no disco, no working tree,
e o `main` remoto continua como estava.
