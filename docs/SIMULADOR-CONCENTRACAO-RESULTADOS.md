# NOVA — Resultados da simulação de concentração (v1, 17/12/2026)

**Status:** resultado experimental. **Não é decisão de protocolo** e não substitui
prova formal. Toda conclusão aqui é reversível por um erro que eu tenha cometido —
e um erro foi cometido e corrigido no caminho, registrado na §5.

**Reprodutibilidade**

| Item | Valor |
|---|---|
| Simulador | `sim/` (TypeScript, Node do app) |
| Especificação | `docs/SIMULADOR-CONCENTRACAO-ESPECIFICACAO.md` |
| Semente padrão | `20261217` |
| Testes | 13, todos passando (`npm test` em `sim/`) |

---

## 1. Resposta curta

**A Postura III, como está formulada, não passa na simulação.** Com teto de stake por
instância e custo por instância, **fragmentar sempre compensa** quando o custo é baixo,
e o atacante com 10–33% do stake obtém **1,04× a 1,87×** o poder que seu capital sugere.
Nenhuma das 64 combinações de `(teto, custo, α)` satisfez os quatro critérios da
especificação.

Mas o resultado mais importante não é esse número. É **por quê**: o teto por instância
pune igualmente quem não fragmenta, e o único jeito de recuperar o peso perdido é
fragmentar. A defesa e o ataque usam o mesmo mecanismo.

---

## 2. Números

Varredura `sim/sweep.ts`: 4 tetos × 4 custos × 4 valores de α, 200 operadores honestos,
comitê de 64, 2.000 rodadas, distribuição Zipf.

**Alavancagem do atacante com α = 33% (poder ÷ fração de stake):**

| Teto por instância | 1 instância | 10 instâncias | 100 instâncias |
|---|---|---|---|
| 0,5% | 0,04 | 0,37 | **1,45** |
| 1,0% | 0,07 | 0,56 | **1,31** |
| 2,0% | 0,12 | 0,85 | **1,20** |
| 5,0% | 0,24 | **1,08** | **1,08** |

Leitura: sem fragmentar, o atacante fica **abaixo** do seu capital (o teto funciona).
Fragmentando em 100 instâncias, ele fica **acima** em todos os tetos testados.

**Efeito do custo de instância** (teto 1%, α 33%): o custo muda o *lucro* do atacante,
mas **não muda a alavancagem** — `1,31` com custo zero e `1,31` com custo 0,002. Custo
não compra poder de volta; ele só encarece a operação. Pior: com custo 0,002 a
sobrevivência dos operadores pequenos cai a **32%**, ou seja, o custo expulsa justamente
quem a Postura III queria proteger.

**Onde a alavancagem vem.** Com teto `c`, um operador com stake `S` tem peso
`min(S, c)` se não fragmentar, e até `c · ⌈S/c⌉` se fragmentar. O peso "perdido" pelos
honestos grandes vira vantagem para quem fragmenta. No cenário de teto 1%, 11 dos 200
operadores honestos estão acima do teto e perdem 23,4 pontos percentuais de peso
agregado — e o atacante, fragmentado, captura parte disso.

**Inclusão.** Com custo zero ou muito baixo, a sobrevivência dos pequenos fica em 100%.
Com custo 0,002, cai para 14–66% dependendo do α. Não existe, na grade testada, um custo
que bloqueie a fragmentação e preserve os pequenos: o custo que machuca o atacante
machuca o pequeno antes, porque o pequeno tem menos receita para absorver.

---

## 3. O que a família linear mostra (baseline)

Com `w_i = s_i` e sorteio com reposição, o resultado é o esperado e serve de calibração
do simulador: alavancagem `1,00` para qualquer número de instâncias, Nakamoto(1/3) = 2
com α = 33%, Gini do poder igual ao Gini do stake (0,7682 vs 0,7690). Ou seja, **o
simulador mede corretamente um sistema linear** — o que dá credibilidade aos números da
Postura III acima.

---

## 4. O que isso significa para a Postura III

A condição registrada em `DECISIONS.md` era: *"se nenhuma calibração de custo de
instância bloquear a fragmentação sem excluir operadores pequenos, a decisão volta à
mesa."* A simulação mostra exatamente isso. Não é uma falha de ajuste de parâmetro: é
uma **contradição estrutural**.

> Teto por instância + custo por instância pune a posse, não a divisão.
> Dividir é sempre a resposta racional, e o custo só pesa em quem tem menos margem.

Isso não invalida o objetivo da Postura III (acumular poder não deve render poder
proporcional). Invalida o **mecanismo escolhido** para chegar lá sem identidade de
operador.

## 5. Erro cometido e corrigido (registro honesto)

A primeira versão do simulador sorteava o comitê **sem reposição** (peso da instância
sorteada virava zero). Isso limitava qualquer instância a **um** slot por comitê, o que
fazia a fragmentação parecer ainda mais vantajosa do que é, e fazia um operador com 33%
em uma instância única receber 1,56% dos slots.

O erro foi encontrado porque a família linear — que deveria dar alavancagem 1,00 —
devolvia 1,29. O sintoma foi rastreado até o sorteio e corrigido em `weighting.ts`
(`drawCommittee` agora faz um sorteio independente por slot). Os números deste documento
são **posteriores** à correção, e há um teste (`drawCommittee gives each slot an
independent weighted draw`) que falha se o comportamento voltar.

Depois da correção, a família linear devolve 1,00 — e a Postura III continua falhando,
por um motivo diferente e mais fundamental.

---

## 6. Caminhos que a simulação sugere investigar (não são recomendações)

Nenhum destes foi simulado ainda. Estão aqui como perguntas, não como propostas:

1. **Peso por operador, não por instância.** Exige saber que duas instâncias são o mesmo
   operador — é a Postura II, rejeitada. Volta pela porta dos fundos.
2. **Teto agregado verificável sem identidade.** Se a instância prova que não é controlada
   por outro operador sem revelar quem é (prova de independência), o teto pode ser aplicado
   ao conjunto. É um problema criptográfico, não econômico.
3. **Peso sublinear no stake com o mesmo tratamento para fragmentação.** `√s` puro já
   falha (1,17); o que falta é um mecanismo que faça `√(nS) = √S`, o que é impossível sem
   agrupar instâncias.
4. **Aceitar a fragmentação como custo normal e atacar o problema pela rotação e pelo
   comitê**, em vez de pelo peso — ou seja, mudar de pergunta.
5. **Reabrir a Postura II como opção do operador**, não como obrigação: quem se identifica
   recebe teto agregado, quem não se identifica aceita teto por instância e perde poder ao
   fragmentar. Isso preserva a privacidade opcional e cria um incentivo à identificação
   sem autoridade central.

O item 5 é o único que, à primeira vista, atende aos dois princípios ao mesmo tempo. Mas
não foi simulado, e "à primeira vista" não vale nada aqui.

---

## 7. Limites deste resultado

- Assume sorteio uniforme e não enviesável. Manipulação de semente é risco separado e não
  modelado — e é crítico para qualquer variante da Postura III.
- Não modela delegação, slashing, falhas de liveness nem reputação.
- Uma única distribuição (Zipf) na varredura principal; as outras três estão implementadas
  e devem entrar na próxima rodada.
- Simulação não é prova. Um resultado negativo derruba uma tese; um positivo não sustenta
  um protocolo.
