# NOVA — O que falta para haver rede: blocos, P2P e estado

**Data:** 17/12/2026
**Status:** levantamento técnico. Não é especificação aprovada nem decisão de protocolo.
Nenhum parâmetro numérico aqui é decisão.

---

## 1. Onde o código está hoje

O crate `nova-core` tem **dados e assinatura**, mas não tem **rede**:

| Existe | Não existe |
|---|---|
| `Transaction` / `Block` / `BlockHeader` (structs) | Hash de bloco verificado (o pai é `String` opaca) |
| CBOR determinístico com limites de recurso | Saldos e estado |
| Hash com separação de domínio (SHA-256 / BLAKE3) | Execução de transações |
| Identidade Ed25519 (`verify_strict` + zeroize) | Taxas |
| `SignedTransaction` com `network_id` de 32 bytes | Consenso e seleção de validadores |
| Decodificação estrita | Rede P2P |
| | Armazenamento persistente |
| | Emissão |

Ou seja: o `Block` atual **não é um bloco de blockchain**. Ele é uma struct com um campo
de texto chamado `previous_block_id`. Nada garante que aponte para um bloco real, nada
garante que o conteúdo seja imutável, e não há como verificar nada sem recalcular tudo.

**Consequência prática:** qualquer trabalho em P2P antes de corrigir isso transporta dados
que não podem ser validados por quem recebe.

---

## 2. Onde o código está agora (atualizado em 17/12/2026)

| Etapa | Estado |
|---|---|
| 1. Hash de bloco real | **Feito** — `block.rs` + `merkle.rs` (árvore, provas, raiz do corpo) |
| 2. Bloco assinado | **Feito** — `signed_block.rs`, com `BlockAuthority` plugável |
| 3. Estado (saldos + nonce) | **Feito** — `state.rs`, esparso, aritmética checada |
| 4. Validação de estado | **Feito** — `validation.rs`, em ordem de custo, com cadeia |
| 5. Armazenamento | **Falta** |
| 6. P2P de blocos | **Falta** |
| 7. Consenso | Parâmetros abertos; o encaixe (`BlockAuthority`) existe |

Testes: 308 no workspace. `fmt` e `clippy -D warnings` limpos.

**Lacuna conhecida:** `BlockHeader` não carrega a raiz de Merkle, então
`validation.rs` a recebe como parâmetro. É o próximo item de formato a mudar.

---

## 3. Ordem correta de construção

A ordem não é arbitrária: cada etapa depende da anterior para poder ser verificada.

```
1. Hash de bloco real          → identidade imutável do bloco
2. Bloco assinado              → autoria verificável
3. Estado (saldos)             → o que uma transação muda
4. Validação de estado         → o que uma transação pode mudar
5. Armazenamento               → sobreviver a reinício
6. P2P de blocos               → propagar o que já é válido
7. Consenso                    → escolher qual cadeia vale
```

Construir 6 antes de 1–4 produz uma rede que propaga mentiras rapidamente. Construir 7
antes de 6 produz consenso sobre nada.

---

## 4. Etapa 1 — Hash de bloco real

**O que muda:** `previous_block_id: Option<String>` vira `Option<BlockHash>`, onde
`BlockHash` é o `Hash256` já existente. O hash do bloco é calculado sobre o **header
serializado deterministicamente**, não sobre o bloco inteiro (as transações entram por um
compromisso — a raiz de Merkle).

**Por que o header e não o bloco inteiro:** permite verificar a ligação entre blocos sem
baixar todas as transações. É o que torna a sincronização leve possível.

**Campos do header no hash:**

```
MAGIC || FORMAT_VERSION || DOMAIN(Block) || NETWORK_ID
    || HEIGHT || PREVIOUS_HASH || MERKLE_ROOT || TIMESTAMP || ...
```

O `NETWORK_ID` entra no hash: um bloco de testnet nunca é válido em mainnet, e vice-versa.
Isso já está no padrão de assinatura de transação e deve valer para blocos.

**O que não está decidido:** algoritmo de hash (SHA-256 ou BLAKE3), formato da raiz de
Merkle, se o header inclui o produtor do bloco.

---

## 5. Etapa 2 — Bloco assinado

Um bloco precisa provar quem o produziu, senão o consenso não tem o que verificar. A
estrutura é a mesma de `SignedTransaction`: assinatura sobre o hash do header, domínio
próprio, `network_id`.

**Questão aberta e importante:** assinar o bloco não é o mesmo que ter autoridade para
produzi-lo. A assinatura prova autoria, não legitimidade. A legitimidade é o consenso —
etapa 7. Isso precisa ficar claro no código para ninguém confundir os dois.

---

## 6. Etapa 3 — Estado e saldos

Hoje não existe saldo. Uma transação diz "alice manda 100 para bob" e nada verifica se
alice tem 100.

**Modelo mínimo:** contas com saldo e nonce (o nonce já existe na `Transaction`).

- `balance: Map<Address, u128>`
- `nonce: Map<Address, u64>`

**Regra de validação mínima:** saldo suficiente, nonce exato (nonce atual + 1), nenhum
overflow (`u128` com `checked_add`/`checked_sub`).

**Decisão pendente que bloqueia esta etapa:** endereço. Hoje o `sender` é uma string com
o formato `nova:...` experimental. Para estado, precisa ser um tipo fixo — o `PublicKey`
de 32 bytes, não uma string. Isso é uma mudança de formato de transação, e portanto uma
decisão que precisa ser registrada antes de escrever código.

---

## 7. Etapa 4 — Validação de estado

Separar **validação estrutural** (já existe) de **validação de estado** (nova):

| Estrutural (existe) | De estado (falta) |
|---|---|
| sender não vazio | sender tem saldo |
| recipient não vazio | nonce está correto |
| sender ≠ recipient | soma não estoura |
| amount > 0 | assinatura válida (existe) |

A ordem importa: estrutural antes de estado, porque validar estado sobre dados malformados
é fonte de bug e de DoS.

**Aplicação atômica:** um bloco só é aplicado se **todas** as suas transações forem
válidas. Aplicação parcial cria estado que não corresponde a nenhuma cadeia válida.

---

## 8. Etapa 5 — Armazenamento

Sem persistência, reiniciar o nó apaga a cadeia. O mínimo é um armazenamento
chave-valor de blocos por hash, mais um índice de altura.

**Requisito de segurança:** gravar o bloco **antes** de considerá-lo parte da cadeia. Se o
processo morrer no meio, o pior caso tem que ser "bloco no disco mas não na cadeia", nunca
"bloco na cadeia mas não no disco".

**O que não está decidido:** formato de armazenamento, se haverá banco embutido ou
arquivos, política de poda.

---

## 9. Etapa 6 — P2P de blocos

Só depois das etapas 1–5 faz sentido. A pergunta que o P2P responde é: *como um nó que
entrou agora descobre a cadeia e confia nela?*

**Mensagens mínimas:**

| Mensagem | Função |
|---|---|
| `version` / `verack` | identificar rede e versão; recusar `network_id` diferente |
| `getheaders` / `headers` | pedir e receber headers para sincronizar |
| `getblocks` / `blocks` | pedir blocos completos |
| `inv` / `getdata` | anunciar e pedir objetos |
| `ping` / `pong` | detectar conexão morta |

**Regras de segurança que não podem ser esquecidas:**

1. **`network_id` no handshake.** Recusar conexão de outra rede antes de qualquer troca.
2. **Limite de mensagem e de buffer por par.** Já existe `ResourceLimits` para CBOR; a
   camada P2P precisa do seu próprio limite, senão um par enche a memória.
3. **Limite de peers e de conexões por IP.**
4. **Validação antes de propagar.** Um bloco inválido é descartado e o par é penalizado;
   nunca repassado. Repassar sem validar é como o nó se torna amplificador de ataque.
5. **Nenhuma confiança no primeiro par.** Sincronizar de um único nó é aceitar a visão
   dele. É por isso que a etapa 7 (consenso) existe — mas até lá, o nó deve pelo menos
   comparar com vários pares e nunca adotar uma cadeia com menos trabalho que a atual.

**O que não está decidido:** transporte (TCP puro, QUIC, libp2p), criptografia de
transporte, descoberta de pares (bootstrap, DHT), se haverá nós sementes.

---

## 10. Etapa 7 — Consenso

Bloqueado por uma decisão que ainda não existe. As duas simulações
(`SIMULADOR-CONCENTRACAO-RESULTADOS.md` e `OPCAO-5-IDENTIFICACAO-OPCIONAL.md`) mostraram
que nem a Postura III nem a opção 5 funcionam. **Não há mecanismo de seleção de
validador aprovado.**

Isso não bloqueia as etapas 1–6: todas funcionam com uma regra provisória explícita
("um produtor fixo em testnet", por exemplo), desde que o código deixe claro que é
provisório e não segurança.

---

## 11. Recomendação de sequência

**Feito:** etapas 1 a 4, em 17/12/2026. O hash do bloco é real e cobre o corpo; o bloco é
assinado com autoridade plugável; o estado tem saldos, nonce e aplicação atômica; e a
validação existe na ordem de custo certa, com checagem de rede e de cadeia.

**Agora:** a raiz de Merkle precisa entrar no `BlockHeader`. Hoje ela é parâmetro de
`validate_block`, o que funciona mas deixa a obrigação no chamador. É uma mudança de
formato com versão nova, e destrava a etapa 5 sem depender de nada.

**Depois:** armazenamento (etapa 5) — sem ele, reiniciar o nó apaga a cadeia.

**Depois:** P2P de blocos (etapa 6).

**Consenso por último**, com os parâmetros do Gasper decididos antes. O encaixe
(`BlockAuthority`) já existe e não bloqueia nada.

Nada nesta página é decisão. A ordem é recomendação.
