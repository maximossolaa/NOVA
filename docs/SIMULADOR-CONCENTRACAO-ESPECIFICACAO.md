# NOVA — Especificação do simulador de concentração e fragmentação (v0.1)

**Data:** 17/12/2026
**Status:** especificação de protótipo. **Nenhum parâmetro aqui é decisão de protocolo.**
**Implementação:** `sim/` (TypeScript, executa com o Node do app). O documento é a fonte de verdade: se o código divergir, o código está errado.

## 1. Pergunta que o simulador responde

Sob a **Postura III** (aprovada em 17/12/2026), a NOVA quer que:

- **(P1)** acumular stake não gere ganho **proporcional** de poder de consenso;
- **(P2)** fragmentar uma posição em várias instâncias **não** aumente o poder agregado;
- **(P3)** operadores pequenos continuem conseguindo entrar e permanecer.

O simulador mede as três ao mesmo tempo. Ele **não prova segurança**. Ele existe para encontrar o ponto em que P2 e P3 se contradizem — que é a condição declarada de reversão da Postura III.

## 2. O que é medido

### 2.1 Poder de consenso (a variável central)

Para uma rodada de comitê de tamanho `k`:

- **poder por rodada** `= (instâncias do operador sorteadas) / k` — voto constante dentro do comitê;
- **poder médio** `= média sobre muitas rodadas` — converge para a fração de peso total do operador **se** o sorteio for proporcional;
- **poder efetivo** = `poder médio` comparado com a fração de stake que o operador detém.

O número que interessa é a **razão de alavancagem**:

```
alavancagem = poder_médio / fração_de_stake
```

- `alavancagem = 1` → o operador tem exatamente o poder que seu capital sugere (comportamento linear).
- `alavancagem > 1` → ele **ganhou** poder acima do capital (a postura falhou).
- `alavancagem < 1` → ele **perdeu** poder (a postura funcionou, mas é preciso checar P3).

### 2.2 Métricas de concentração

| Métrica | Definição usada | Por que |
|---|---|---|
| **Nakamoto** | menor número de operadores cuja soma de poder médio ≥ 1/3 | limiar explícito: bloquear finalidade |
| **HHI** | `Σ (participação_i)²` sobre operadores | concentração econômica |
| **Gini** | sobre stake por operador | desigualdade |
| **Gini de poder** | sobre poder médio por operador | desigualdade **efetiva** (o que importa) |

### 2.3 Métricas de inclusão (P3 — as que costumam ser esquecidas)

| Métrica | Definição |
|---|---|
| **operadores ativos** | quantos operadores têm lucro ≥ 0 no cenário |
| **taxa de sobrevivência** | fração dos operadores pequenos que continuam com lucro ≥ 0 |
| **piso de entrada** | menor stake com o qual um operador novo é lucrativo |

Um cenário que "resolve" a concentração matando todos os operadores pequenos é **reprovado**, não aprovado.

### 2.4 Economia por rodada (para P2 e P3)

```
receita_i = peso_i × R_total          (recompensa de consenso da rodada)
custo_i   = c_inst × instâncias_i + custo_operacional
lucro_i   = receita_i − custo_i
```

`c_inst` é o custo de instância — **o número que a simulação precisa descobrir**, não um dado.

## 3. Modelo de sorteio (as famílias a comparar)

Todas as variantes recebem o mesmo conjunto de instâncias elegíveis e o mesmo `k`.

### S1 — Linear por instância (baseline, Postura I)

```
peso_instância = stake_da_instância
```

Sorteio proporcional ao stake. É o PoS clássico. Serve de referência: tudo que a Postura III faz tem que ser melhor que isto em P1/P2, sem piorar P3 demais.

### S2 — Linear com teto de stake efetivo

```
peso_instância = min(stake_da_instância, teto)
```

Instância acima do teto não ganha peso. Testa se o teto sozinho já impede a acumulação, e mostra exatamente como ele é contornado por fragmentação quando `c_inst = 0`.

### S3 — Linear com teto + custo de instância (a hipótese da Postura III)

```
peso_instância = min(stake_da_instância, teto)
custo_por_instância = c_inst
```

A fragmentação deixa de ser gratuita. O operador que divide `S` em `n` instâncias paga `n × c_inst` para manter o mesmo peso total — e o peso total **não aumenta** porque cada pedaço já está abaixo do teto.

### S4 — Côncavo por instância (o alerta da pesquisa)

```
peso_instância = √(stake_da_instância)
```

Incluído **de propósito** para reproduzir o resultado conhecido: fragmentar aumenta o peso agregado (`√(nS) > √S`). Se o simulador não reproduzir esse efeito, o simulador está errado.

## 4. Modelo de atacante

O atacante é um operador com fração `α` do stake total e liberdade para:

- escolher **quantas instâncias** criar (`n ∈ {1, 2, 5, 10, 25, 50, 100}`);
- escolher **como dividir** o stake entre elas (igual ou desigual);
- pagar `n × c_inst` de custo.

O atacante é **racional e informado**: escolhe `n` que maximiza seu poder líquido. O simulador varre `n` e reporta a melhor estratégia dele — não a mais conveniente para a NOVA.

## 5. Cenários obrigatórios

| Dimensão | Valores |
|---|---|
| Distribuição de stake | uniforme; Zipf (s≈1); Pareto (α=1.5); um dominante + cauda |
| Operadores | 50, 200, 1000 |
| Stake do atacante `α` | 0.10, 0.20, 0.33, 0.51 |
| Instâncias por operador | 1, 2, 5, 10, 25, 50, 100 |
| Tamanho do comitê `k` | 21, 64, 128, 256 |
| Custo de instância `c_inst` | 0, 0.0001, 0.001, 0.01 (em fração do stake total por época) |
| Teto de stake efetivo | 0.5%, 1%, 2%, 5% do stake total |
| Rodadas | 10.000 por cenário, semente fixa |

## 6. Critério de aprovação da Postura III

A Postura III é **sustentável** se existir **alguma** combinação `(c_inst, teto, k)` em que, simultaneamente:

1. `alavancagem(atacante) ≤ 1.0` para todo `α` e todo `n` — fragmentar não compensa;
2. `Nakamoto ≥ 10` para `α = 0.33` — não há captura por um terço;
3. `taxa de sobrevivência ≥ 0.80` dos operadores pequenos — inclusão preservada;
4. `lucro(atacante) ≤ lucro` de um operador honesto com o mesmo stake — sem arbitragem.

**Se nenhuma combinação satisfizer as quatro**, a Postura III falhou na simulação e a decisão volta à mesa, conforme registrado em `DECISIONS.md`. O relatório deve declarar isso explicitamente, não maquiar.

## 7. O que o simulador NÃO modela (limitações declaradas)

- **Sorteio enviesável.** Assume aleatoriedade uniforme e verificável. Manipulação de semente é risco real e fica fora do escopo — precisa de NIP próprio.
- **Falhas e liveness.** Não modela validadores offline, partições ou falhas correlacionadas por provedor.
- **Delegação.** Não modela delegadores; assume que o stake está com o operador.
- **Slashing e reputação.** Não modela penalidades nem histórico de desempenho.
- **Mercado.** `c_inst` é exógeno; não modela se o custo é realmente imposto no protocolo.
- **Prova formal.** Simulação não substitui prova matemática nem auditoria.

Qualquer resultado deve ser lido com essas ausências em mente.

## 8. Reprodutibilidade

- Semente explícita em todo cenário; mesma semente → mesmos números.
- Todos os resultados publicados com: semente, versão do simulador, commit e o conjunto completo de parâmetros.
- Nenhum resultado é publicado sem o cenário que o produziu.
