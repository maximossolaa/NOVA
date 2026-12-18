# NOVA — Revisão profunda do núcleo Rust, 17/12/2026

**Data:** 17/12/2026
**Escopo:** tudo o que existe em `crates/nova-core` — 22 módulos, ~14 mil linhas, 430 testes.
**Método:** leitura módulo a módulo, execução da suíte em debug e em release, `clippy -D
warnings`, e **uma sonda escrita para tentar quebrar o caminho de aceitação** em vez de
confiar nos testes que já existiam.

**Resultado em uma linha:** o núcleo faz o que diz que faz, e a coisa mais grave que ele
tem não é um bug — é que **um bloco pode mover dinheiro sem que o dono do dinheiro tenha
assinado nada**. Isso é consequência de uma peça que ainda não existe, e o perigo é que ela
não está listada como pendência em lugar nenhum.

---

## 1. O que foi executado

| Verificação | Resultado |
|---|---|
| `cargo test` (debug) | 430 testes, 0 falhas |
| `cargo test --release` | 430 testes, 0 falhas |
| `cargo fmt --all -- --check` | limpo |
| `cargo clippy --all-targets --all-features -D warnings` | limpo |
| `cargo tree` | 0 avisos de versão, sem duplicação de crate criptográfico |
| CI (`.github/workflows/rust-core.yml`) | cobre fmt, check, clippy, test — **não** roda em release |

Nada disso é elogio: significa que **as falhas que restam não são as que a suíte sabe
procurar**.

---

## 2. Achado crítico: transação sem assinatura

### 2.1 O que a sonda fez

Escrevi um teste que monta um gênese alocando 1.000.000 para o endereço `1`, grava no
`BlockStore`, e então grava um bloco de altura 1 contendo **uma transferência de 500.000 do
endereço `1` para o endereço `99`** — uma transação que ninguém assinou. O bloco é assinado
pelo produtor, como qualquer bloco. Depois chamei `Node::load`.

### 2.2 O que a sonda encontrou

```
RESULT: node loaded the chain
  address(1) balance = 500000
  address(99) balance = 500000
  VERDICT: a transfer nobody signed was applied = true
```

**O nó aceitou.** Nenhuma verificação recusou. A cadeia é considerada válida, o `state_root`
do header bate, e o dinheiro mudou de dono.

### 2.3 Por que isso acontece

`Transaction` carrega `sender`, `recipient`, `amount`, `nonce` — e **nada mais**.
`SignedTransaction` existe, é completo, é testado, tem domínio próprio e verifica que o
remetente é o dono da chave. Mas `Block.transactions` é `Vec<Transaction>`, não
`Vec<SignedTransaction>`, e `validate_block` nunca vê uma assinatura de transação.

A regra que protege o dinheiro hoje é **uma só**: "só o produtor autorizado assina o bloco".
Isso funciona enquanto o produtor é honesto. No dia em que o produtor é o atacante — e é
exatamente contra ele que um consenso existe —, ele move qualquer saldo de qualquer conta.

### 2.4 Por que a suíte não pegou

Porque **não havia um teste que tentasse**. Todos os testes de `validate_block` usam
transações criadas pelo próprio teste, com o remetente já financiado, e a pergunta "quem
autorizou esta transferência?" nunca foi feita em voz alta. É o modo mais comum de falha em
software de segurança: a suíte testa o que o autor pensou, e o autor não pensou nisso.

### 2.5 O que isso NÃO é

Não é uma regressão que eu introduzi: o código está assim desde `9dc3862` (estado) e o
`SignedTransaction` nunca foi ligado ao bloco. Também não é uma decisão registrada — não há
linha em `DECISIONS.md` dizendo "transações sem assinatura, por enquanto".

### 2.6 O que fazer

Duas opções, e a escolha é do fundador:

**(a) Ligar `SignedTransaction` ao bloco.** `Block.transactions: Vec<SignedTransaction>`.
`validate_block` verifica cada assinatura antes de aplicar. É a correção certa, e é o
caminho que a arquitetura já prevê — o tipo existe, o formato existe, o código está pronto.
Custo: muda o formato de bloco no fio (`signed_block_codec`), muda os vetores CBOR fixos,
muda `merkle_root` (a folha passa a ser a transação assinada), e invalida qualquer cadeia já
gravada. Como não há rede, é o momento mais barato possível para fazer.

**(b) Declarar a lacuna.** Se a decisão for adiar, ela precisa estar escrita em
`DECISIONS.md` e no README com estas palavras: *nesta versão, quem produz o bloco pode mover
qualquer saldo, e a única coisa que protege o registro é a honestidade do produtor*. Sem
essa frase, alguém pode rodar este código achando que ele é seguro.

**Recomendação:** (a), e antes de qualquer coisa que dependa de duas pessoas — porque um
`MultisigAuthority` que exige 2-de-3 assinaturas de **produtores** não protege nada se
qualquer um deles puder mover o saldo de qualquer conta.

---

## 3. Achados de gravidade média

### 3.1 A altura do bloco não é verificada

`validate_block` confere rede, estrutura, pai, merkle, assinatura, autoridade e estado — mas
**nunca compara `header.height` com a altura que o pai implica**. A ligação pelo pai é
verificada, então o bloco realmente estende a ponta; mas nada impede que ele diga altura
9000 em cima de altura 3.

Consequência: o `BlockStore` indexa por altura, então o índice ganha um buraco, e dois nós
podem discordar sobre o comprimento da cadeia. `Node::load` detecta a inconsistência **ao
reler o disco** — tarde, e só para aquele nó.

A correção exige que `validate_block` receba a altura esperada (o pai é `Option<BlockHash>`,
não carrega altura). É uma mudança de assinatura pequena e um teste novo.

**Estado:** o `HeightMismatch` foi declarado e revertido nesta revisão, porque a checagem
parcial (só "gênese é zero, o resto é ≥ 1") **não é a checagem**, e uma checagem parcial com
nome de completa é pior que nenhuma. Fica como pendência explícita.

### 3.2 O tipo de produção está sem nome

`AcceptAllAuthority` aceita qualquer assinatura válida de qualquer chave. Ele é honesto no
próprio nome e no próprio comentário ("This provides no security"), mas **não há nada no
código que impeça um nó de ser construído com ele** e ainda assim anunciar a rede. Um nó com
`AcceptAllAuthority` é uma rede em que qualquer pessoa produz blocos.

Isso é aceitável num protótipo; não é aceitável quando existir transporte real. A correção
não é proibir o tipo — é o `Version` do P2P declarar a autoridade, e o par decidir se aceita
conversar com quem produz sem permissão. Hoje o `Version` não carrega essa informação.

### 3.3 O `main.rs` é fóssil

O binário monta um bloco vazio, chama `validate_structure` e imprime duas linhas. Ele não
usa estado, não usa store, não abre socket, não fala o protocolo. Existe desde a primeira
etapa e não acompanhou nada.

Duas saídas: **remover** o binário (o crate é biblioteca; o CI não o precisa), ou
transformá-lo num comando real — o que é uma tarefa de ferramenta, não de protocolo.

**Recomendação:** remover. Um binário que finge ser um nó é pior que não ter binário.

### 3.4 O cabeçalho do `lib.rs` está desatualizado e contradiz o código

O doc-comment do crate diz:

> *"Balances, networking, mining, staking, and consensus are not implemented."*

Balances existem (`state.rs`), rede existe (`p2p.rs` + `transport.rs`). Um leitor que abre o
arquivo principal lê algo falso na primeira linha. Correção trivial, e importante: o
primeiro texto que alguém lê não pode mentir sobre o estado do projeto.

### 3.5 O README não menciona o código

O README lista "Pendências técnicas importantes" com onze itens que **já estão resolvidos ou
parcialmente resolvidos** no código (consenso, política monetária, modelo de validadores,
escalabilidade, stack de implementação) e não diz em lugar nenhum que existe um núcleo Rust
com 430 testes, um formato de bloco, um store persistente e um transporte TCP. A seção
"Estado atual" fala só de direções aprovadas.

Para um projeto cujo princípio é "transparência intelectual", essa é a maior lacuna de
documentação que existe hoje: **o repositório faz mais do que o README diz**.

### 3.6 Não há `SECURITY.md`

Um projeto de infraestrutura monetária sem um canal declarado para relato de falha de
segurança está pedindo que a falha apareça num tweet. Já estava na revisão de 17/12 e
continua aberto.

---

## 4. O que pode ser **retirado**

### 4.1 `block_transaction_count` (validation.rs)

Função de uma linha que devolve `block.transactions.len()`, usada só por um teste que testa a
si mesma. Não é API, é ruído.

### 4.2 `block_identity` (validation.rs)

Delega para `block_hash_from_body` sem acrescentar nada. Duas portas para a mesma operação,
e a segunda com um nome que sugere que identidade e validade são coisas separadas — que é
justamente a confusão que o comentário tenta desfazer.

### 4.3 O binário `main.rs`

Ver §3.3.

### 4.4 `MultisigAuthority`, por enquanto

Implementado em `fa4ef1f` e **sem uso real**: com a resposta "com ninguém" do fundador, ele
não configura nenhuma rede. E, depois do §2, ele não protege nada que valha — assinatura de
produtor não é a peça que falta.

Não precisa ser apagado (é pequeno, testado, e é a forma que a etapa 7 vai precisar), mas
deve parar de aparecer como "próximo passo" no roadmap. **Um tipo que existe e não é usado é
uma promessa, não uma capacidade.**

### 4.5 `docs/PR-prototype-rust-core.md`

Nunca commitado, solto no diretório de trabalho há semanas. Ou vira o corpo do PR #1, ou sai.

---

## 5. O que deve ser **mantido sem tocar**

| Peça | Por que está certa |
|---|---|
| Ordem da validação (estrutura → pai → merkle → assinatura → autoridade → estado) | Custo crescente; autoridade depois da assinatura impede que um bloco forjado sonde a regra |
| Ordem de gravação do `BlockStore` (bloco durável **antes** do índice) | Pior caso é bloco órfão, nunca índice apontando para o nada |
| `state_root` comparado **depois** de aplicar transações | Rejeita pelo motivo verdadeiro, não por uma raiz que o bloco nunca poderia produzir |
| Limites de par separados dos limites do nó | O que se guarda no disco não é o que se aceita de estranho |
| `FrameReader` | O único lugar que sabe que TCP é fluxo; testado com socket real byte a byte |
| Relay que só repassa bloco aceito | É a diferença entre um nó e um amplificador |
| `classify_refusal` (culpa do par vs. não) | Sem isso, a primeira divisão da rede transforma todo par honesto em suspeito |
| Merkle com nó ímpar promovido e domínios separados | Correto, e as limitações estão documentadas |

---

## 6. Ordem recomendada

1. **Ligar `SignedTransaction` ao bloco** (§2). É a única coisa aqui que é segurança de
   verdade, e fica mais barata a cada dia que passa sem rede.
2. **Verificar a altura** (§3.1), junto com o item 1, porque os dois mexem em
   `validate_block` e nos vetores de teste.
3. **Corrigir o cabeçalho do `lib.rs`** (§3.4) e a seção de estado do README (§3.5).
4. **`SECURITY.md`** (§3.6).
5. **Retirar** §4.1, §4.2, §4.3.
6. Só então voltar a construir: descoberta de par, e depois consenso.

O item 1 não é opcional. Os outros podem esperar uma semana; ele não pode esperar a segunda
pessoa aparecer.

---

## 7. O que esta revisão não afirma

- Não afirma que o resto está correto: afirma que as 430 provas que existem passam, e que a
  sonda mais óbvia encontrou o que elas não procuravam.
- Não afirma que `SignedTransaction` resolve tudo: falta taxa, falta limite de tamanho por
  bloco na validação (existe no decode), falta política de mempool.
- Não registra nenhuma decisão. §2.6 é escolha do fundador, e até ela ser feita, o código
  continua como está.
