# NOVA — Emissão: onde o dinheiro nasce, e por que isso não pode esperar

**Data:** 17/12/2026
**Status:** análise técnica e recomendação. **Não é decisão aprovada.** Só entra em
`DECISIONS.md` se o fundador registrar.

---

## 1. O problema que o código encontrou

Ao ligar validação e armazenamento num nó (`node.rs`, commit `668e332`), apareceu um
buraco que nenhum teste de unidade anterior podia mostrar:

> **O nó não consegue reconstruir a própria cadeia do disco.**

O motivo não é um bug. É que o gênese do protótipo gasta dinheiro que nenhuma transição
de estado criou. `State::apply_transaction` só move saldo entre contas que já existem
(`UnknownSender` para conta que não existe); não existe `mint`, `credit` é chamado de fora,
e nenhuma transação cria dinheiro.

Isso é correto do ponto de vista de segurança — qualquer coisa que crie saldo do nada
dentro de uma transação seria uma impressora de dinheiro — e é exatamente por isso que a
emissão tem que ser decidida **antes** da rede, e não depois.

Um nó que "consegue" reconstruir uma cadeia cujo gênese gastou dinheiro não emitido é um
nó que inventa a origem dos fundos. Os testes fixam a recusa em vez de contorná-la.

---

## 2. As três perguntas que emissão tem que responder

Emissão não é um número. São três decisões independentes, e confundi-las é o erro clássico:

| Pergunta | O que decide | Se ficar aberta |
|---|---|---|
| **Quanto nasce** | a curva de oferta ao longo do tempo | a unidade não tem escassez definida |
| **Quem recebe** | validador, tesouro, quem queimou, todos | a rede não tem como pagar segurança |
| **Como é verificável** | onde o crédito aparece no estado, e como um nó novo confere | cada nó pode discordar do saldo inicial |

A terceira é a que o protótipo esbarrou. As duas primeiras são escolha de desenho.

---

## 3. O que as três referências fazem

### Bitcoin

- **Quanto:** 50 BTC por bloco, halving a cada 210.000 blocos, teto de 21 milhões.
- **Quem:** quem achou o bloco (coinbase).
- **Verificável:** a transação coinbase está dentro do bloco; a regra "soma das saídas ≤
  soma das entradas + subsídio" é checada por cada nó. Não existe estado global de oferta;
  a oferta é a soma de tudo que já foi criado, e cada nó a deriva da cadeia.

**Consequência:** a verificação é *local ao bloco*. Um nó novo não precisa confiar em
ninguém para saber a oferta — ele soma.

### Ethereum

- **Quanto:** emissão por época, ajustada pela participação total apostada, para manter o
  retorno dos validadores estável. Sem teto.
- **Quem:** validadores que atestaram e propuseram; mais a gorjeta de prioridade das taxas.
- **Verificável:** o crédito é um efeito de estado da época (o *state transition*), não uma
  transação. O consenso (Gasper) é quem define quem recebe.

**Consequência:** a emissão depende do consenso. Não dá para verificar a emissão sem saber
quem eram os validadores — e isso é o que a NOVA escolheu como base (Gasper).

### Solana

- **Quanto:** inflação anual decrescente até um piso (hoje ~1,5% ao ano, com 50% para
  validadores e 50% para staking).
- **Quem:** validadores, proporcional à participação.
- **Verificável:** créditos de época, como Ethereum, mas calculados por um programa de
  sistema com parâmetros que mudam por governança.

---

## 4. O que a escolha de consenso já obriga

A NOVA escolheu **Gasper** como base (17/12/2026). Isso **já determina** parte da resposta:

1. **A emissão será efeito de estado por época, não transação dentro do bloco.** Gasper
   tem épocas, comitês e atestações; o pagamento é consequência delas. Fazer emissão como
   transação coinbase misturaria dois modelos e criaria duas contabilidades.
2. **Quem recebe é decisão do consenso**, não da transação. Portanto a regra de emissão
   mora junto com a regra de consenso — e precisa ser determinística e verificável por
   qualquer nó que tenha a cadeia.
3. **O gênese precisa de uma regra de saldo inicial explícita.** Com Gasper, isso costuma
   ser um conjunto de depósitos iniciais registrados no próprio gênese (o *genesis
   state root* do Ethereum é exatamente isso: o estado inicial inteiro entra no hash do
   gênese).

**O que isso resolve no código:** `BlockHeader` ganharia um `state_root`, e o gênese
carregaria o estado inicial inteiro no seu compromisso. Um nó que reconstrói confere o
`state_root` do gênese contra o estado que ele reconstruiu — se não bate, a cadeia não é a
cadeia. É o que fecha o buraco encontrado, e não exige inventar saldo em lugar nenhum.

**Feito em 17/12/2026 (commit `680fb7c`):** o `state_root` existe. `state_root.rs`
compromete-se com o estado inteiro, o header o carrega, o hash de bloco o inclui e
`validate_block` recusa um bloco cujo estado produzido não é o estado afirmado.
**Não é prova:** é um hash único sobre o estado todo, bom para comparar dois nós e para
amarrar o estado ao header, insuficiente para provar o saldo de uma conta sem o estado
completo. Prova exige árvore; cliente leve fica para depois.

---

## 5. Recomendação (não aprovada)

**Recomendação:** teto fixo, decrescente, com emissão paga a validadores, e estado inicial
inteiro no compromisso do gênese.

| Item | Recomendação | Por quê |
|---|---|---|
| Teto | **sim, fixo** | é o que diferencia de Ethereum e sustenta "escassez" como propriedade verificável |
| Curva | decrescente por época até um piso, não halving | halving brusco é ruim para um consenso baseado em staking: o retorno cai de repente e validadores saem de uma vez |
| Quem recebe | validadores que atestam e propõem | é o custo de segurança; pagar outra coisa é subsídio |
| Taxas | queimadas ou para o proponente | decisão separada; queimar reforça o teto |
| Saldo inicial | **dentro do compromisso do gênese** | é o único jeito de um nó novo conferir sem confiar em ninguém |
| Parâmetros | **abertos** | dependem do tamanho do conjunto de validadores e do custo-alvo de segurança — etapa 7 |

**O que eu não recomendo:** emissão sem teto (perde a propriedade de escassez que dá
sentido ao nome), e emissão como transação coinbase (mistura dois modelos de contabilidade
e é incompatível com o pagamento por época do Gasper).

---

## 6. O que precisa ser decidido antes de escrever a primeira linha

Em ordem de dependência:

1. **Teto:** existe ou não? (Recomendação: sim.)
2. **Curva:** como o subsídio decresce, e até onde.
3. **Divisão:** quanto para quem propõe, quanto para quem atesta.
4. **Taxas:** queimadas, para o proponente, ou divididas.
5. **Gênese:** quem está no estado inicial, e por qual critério (é a decisão mais política
   do projeto — é literalmente "quem começa com dinheiro").

**A 5 é a que não é técnica.** As quatro primeiras são engenharia; a quinta é a pergunta
"para quem a NOVA existe", que continua sem resposta registrada. Sem ela, o gênese pode
ser escrito de qualquer jeito e o projeto continua sem saber a quem serve.

---

## 7. O que já dá para fazer sem decidir nada

Sem nenhuma das cinco decisões, dois itens são puramente técnicos e fecham o buraco do nó:

1. ~~**`state_root` no `BlockHeader`**~~ — **feito** (`680fb7c`). O header compromete-se com
   o estado depois do bloco. Não decidiu emissão nenhuma; tornou o estado verificável.
2. **Regra de gênese explícita no código** — um gênese carrega o estado inicial, e o nó
   confere. Também não decide *quem* está lá; só garante que o que está lá é o que foi
   assinado. **É o próximo item.**

Depois disso, o nó reconstrói a própria cadeia e a etapa 6 (P2P) pode começar sem que a
emissão esteja decidida. É o caminho que recomendo.

**Feito em 17/12/2026 (commit seguinte):** o gênese carrega a alocação inicial no
próprio corpo do bloco, o header se compromete com o estado que ela produz, e
`Node::load` reconstrói esse estado a partir do gênese — sem ser informado de nada.
O nó reconstrói a própria cadeia. `genesis.rs` cuida da alocação (ordem canônica,
sem endereço repetido, sem saldo zero, soma conferida contra um teto que é
argumento e não constante). O que continua NÃO decidido: o teto, a curva, quem
está no gênese.

### O que exatamente faltava no item 2 (histórico)

O `state_root` do gênese já é o compromisso com o estado inicial — a peça existe. O que falta
é **onde o estado inicial vem**: hoje o nó começa vazio e nenhum bloco pode creditar
ninguém, então um gênese com alocações não tem como ser reconstruído. A forma que fecha
isso, sem decidir emissão:

- o gênese carrega as alocações iniciais no próprio bloco (uma lista de endereço e saldo,
  coberta pelo `state_root` do header);
- `Node::load` reconstrói esse estado a partir do gênese, em vez de começar vazio;
- a soma das alocações é conferida contra o teto (quando o teto existir) — antes disso, é
  conferida contra si mesma.

Isso não responde "quem está no gênese", que é a pergunta política. Responde "como um nó
novo sabe que o estado com que começou é o que foi assinado".
