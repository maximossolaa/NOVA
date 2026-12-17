# NOVA — Reaproveitar o que já foi testado: Bitcoin, Ethereum e Solana

**Data:** 17/12/2026
**Status:** a recomendação da §4 foi **aprovada pelo fundador em 17/12/2026** e está
registrada em [`DECISIONS.md`](DECISIONS.md), linha "Consenso". O resto do documento
continua sendo análise.

**A pergunta:** em vez de inventar um mecanismo anti-concentração que já falhou duas vezes
na simulação, por que não usar o que já roda e está testado há anos? O que Bitcoin,
Ethereum e Solana usam, e qual serve para a NOVA?

---

## 1. O que cada um usa, de fato

### 1.1 Bitcoin — prova de trabalho

| Peça | Como funciona |
|---|---|
| Direito de produzir bloco | Resolver um quebra-cabeça de hash. Custo: energia e hardware |
| Escolha da cadeia | A com mais trabalho acumulado |
| Peso do voto | Nenhum. Não há votação |
| Limite de poder | Nenhum limite explícito. Quem tem 51% do hash rate reescreve a cadeia |
| Custo de fragmentar identidade | Irrelevante: identidade não existe, o recurso é o hash rate |

**O ponto central:** o poder no Bitcoin não é um título guardado, é trabalho **gasto**.
Hash rate não se acumula num cofre; ele se gasta a cada bloco, e no bloco seguinte todo
mundo começa do zero. É por isso que fragmentar identidade não rende nada: não existe
identidade a fragmentar.

**O preço:** consumo de energia, e a mineração se concentrou em pools grandes de qualquer
forma (não por design, mas por economia de escala).

### 1.2 Ethereum — prova de participação com finalidade

| Peça | Como funciona |
|---|---|
| Direito de produzir bloco | Depósito de 32 ETH por validador; escolhido por sorteio ponderado pelo depósito |
| Escolha da cadeia | LMD-GHOST (o ramo mais pesado em votos) |
| Finalidade | Casper FFG: checkpoint confirmado com 2/3 dos votos, em épocas de 32 slots |
| Peso do voto | Proporcional ao stake |
| Limite de poder | Nenhum teto por operador. O limite é econômico: 2/3 para finalizar |
| Custo de fragmentar identidade | Nenhum — e **não precisa**: o peso é o stake, e stake se divide igual, então fragmentar não rende nada além do que já se tem |

O mecanismo que faz isso funcionar é chamado Gasper, e é a combinação de LMD-GHOST com
Casper FFG ([Buterin, *Combining GHOST and Casper*](https://arxiv.org/pdf/2003.03052);
[Zanolini, *The Ethereum Consensus Protocol*](https://assets.super.so/c5596fda-7178-493e-80ee-92d7f5b7acff/files/7b3fd168-d26c-4d87-856f-d8098c434119.pdf)).

**O ponto central, e é o mais importante para a NOVA:** Ethereum **não tenta** impedir
concentração. Ele faz a coisa oposta — aceita que o peso seja exatamente proporcional ao
stake e garante que seja **estritamente** proporcional. A defesa não é contra ter muito
stake; é contra ter muito stake **render mais do que o proporcional**. Não há ganho de
escala: 1.000 validadores de 32 ETH votam exatamente como 32.000 ETH votando juntos.

**O preço:** um operador com 33% do stake tem 33% do poder. A rede depende de que nenhum
operador chegue a 2/3 — e depende de confiança institucional nisso, não de mecanismo.

### 1.3 Solana — prova de participação com relógio e votação

| Peça | Como funciona |
|---|---|
| Ordenação temporal | Proof of History: um hash sequencial encadeado, verificável por qualquer nó, que dá noção de tempo antes do consenso |
| Direito de produzir bloco | Líder escolhido por stake, com calendário fixo de slots |
| Consenso | Tower BFT: votos ponderados por stake, com bloqueio otimista (lockout) |
| Finalidade | 2/3 do stake efetivo |
| Peso do voto | Proporcional ao stake efetivo |
| Custo de fragmentar identidade | Nenhum — mesma razão do Ethereum |

O Tower BFT **assume explicitamente que cada votante com stake é um validador
individual** ([Anza, *Tower BFT*](https://docs.anza.xyz/implemented-proposals/tower-bft)), e
a confirmação exige 2/3 do stake efetivo
([GridPlus](https://docs.gridplus.io/blockchain-basics/solana/tower-bft)).

**O ponto central:** Solana também não limita poder por operador. A diferença para o
Ethereum está no desempenho (relógio global permite blocos rápidos), não na distribuição de
poder.

**O preço:** hardware de validador caro, o que concentra na prática. É o oposto de
"participação ampla e não dependente de riqueza".

---

## 2. O que os três têm em comum — e o que isso diz sobre a NOVA

| | Bitcoin | Ethereum | Solana |
|---|---|---|---|
| Teto de poder por operador | Não existe | Não existe | Não existe |
| Peso proporcional ao stake | Não se aplica | Sim, e estritamente | Sim |
| Anti-Sybil por identificação | Não | Não | Não |
| Fragmentar rende poder extra | Não (não há identidade) | Não (peso é linear) | Não (peso é linear) |
| O que impede abuso | Custo de energia | 2/3 do stake + incentivo econômico | 2/3 do stake + incentivo econômico |

**A conclusão desconfortável, e ela contradiz o caminho que a NOVA tomou:**

> Nenhuma das três redes que funcionam tenta fazer o que a Postura III pede.

A Postura III quer uma coisa que nenhuma produção em escala tem: **um teto que faça
acumular stake deixar de compensar**. As três redes funcionam aceitando o contrário — que
acumular stake compensa, proporcionalmente, e só proporcionalmente.

A razão pela qual as três funcionam e a NOVA não consegue fechar o desenho é a mesma que a
simulação mostrou duas vezes: **se acumular stake deixa de compensar, a rede precisa saber
quem é o operador para aplicar o teto.** Bitcoin escapa disso porque não usa stake. Ethereum
e Solana escapam porque não impõem teto.

---

## 3. As opções reais para a NOVA

### 3.1 Copiar o Ethereum (Gasper)

**O que é:** sorteio ponderado por stake, LMD-GHOST, Casper FFG, 2/3 para finalizar,
slashing.

**O que resolve:** é o consenso de produção mais testado depois do Bitcoin. Finalidade
explícita, que o Bitcoin não tem. Peso estritamente linear — a simulação mostraria
leverage 1,00 sem esforço, porque é o que o desenho é.

**O que não resolve:** a Postura III morre. Um operador com 40% tem 40%.

**Custo de engenharia:** alto, mas conhecido. Sorteio verificável, comitê, votação,
slashing, fork choice, sincronização. É o caminho com mais literatura e mais implementações
de referência para consultar.

**Risco:** depende de que nenhum operador chegue a 2/3. É a mesma dependência do Ethereum, e
o Ethereum tem US$ bilhões de stake. A NOVA não terá essa profundidade por muitos anos.

### 3.2 Copiar o Solana (PoH + Tower BFT)

**O que resolve:** desempenho. Ordenação global verificável.

**O que não resolve:** nada sobre concentração, e piora o acesso — exige hardware caro, o
que contradiz o princípio de 16/12 ("participação ampla e não dependente de riqueza").

**Custo de engenharia:** o mais alto dos três. Proof of History, Turbine, calendário de
líderes, lockout, otimizações de runtime. Uma equipe pequena não chega lá.

**Veredito:** não serve para o estágio atual do projeto.

### 3.3 Copiar o Bitcoin (PoW)

**O que resolve:** é o desenho mais simples de todos, e o único em que fragmentar identidade
é literalmente impossível de importar.

**O que não resolve:** consome energia, e o projeto já rejeitou isso implicitamente ao
escolher PoS.

**Custo de engenharia:** baixo — o algoritmo é simples. Mas a economia (mineração) é que é
difícil, não o código.

### 3.4 Modelo C (o que já está aprovado) sobre base Ethereum

O Modelo C aprovado em 16/12 diz: elegibilidade combina critério econômico **e** critério
técnico/de desempenho — não só patrimônio, não só reputação.

**Isso já está mais perto do Ethereum do que parece.** O Ethereum só exige 32 ETH; não
exige competência. Adicionar um critério técnico de desempenho (uptime, taxa de participação
em votos, latência de propagação) é uma **extensão** do Gasper, não um consenso novo.

**O que isso resolve:** eleva o custo de operar mal, sem tocar no sorteio nem no peso.
Um operador grande e incompetente perde peso; um operador pequeno e competente mantém.

**O que não resolve:** concentração de capital. Não há teto.

---

## 4. A recomendação, e o que ela custa

> **Aprovada em 17/12/2026.** Registrada em [`DECISIONS.md`](DECISIONS.md), linha
> "Consenso". O texto abaixo fica como estava quando foi proposto.

**Recomendação: usar o Gasper do Ethereum como base, com o Modelo C como camada de
elegibilidade por desempenho em cima, e registrar explicitamente que a NOVA não tem teto
de poder por operador.**

Concretamente:

1. **Sorteio e peso:** iguais aos do Ethereum. Peso estritamente linear ao stake.
2. **Finalidade:** Casper FFG, 2/3 para finalizar.
3. **Fork choice:** LMD-GHOST.
4. **Modelo C:** além do depósito mínimo, exigir desempenho medido — participação em
   votos e uptime — para continuar elegível. Quem fica fora perde peso por não votar.
5. **Sem teto, sem identificação.** Documentar o limite honestamente.

**O que essa escolha resolve:** destrava o consenso. Não há mais nada a inventar, e as
duas simulações de mecanismos próprios deixam de ser necessárias.

**O que ela custa, e é preciso dizer em voz alta:** a Postura III morre formalmente. O
princípio de 16/12 ("patrimônio isoladamente não determina poder ilimitado de consenso") deixa
de ser cumprido pelo consenso e passa a ser cumprido apenas por **consequências
econômicas** — ter muito stake rende muito, e atacar rende a perda do stake.

Se isso é aceitável é decisão do fundador, não minha. Mas é uma escolha entre:

- **Postura III**, que não tem mecanismo que funcione, segundo as duas simulações;
- **Gasper**, que funciona em produção há anos, e não tem teto.

**A minha opinião, e é só opinião:** um consenso que funciona sem o diferencial é melhor que
um diferencial que impede o consenso de existir. E o diferencial que resta é real e não
depende de consenso: Rust com limites de recurso verificados, agilidade criptográfica,
endereço que sobrevive à troca de esquema. Nenhuma das três redes tem isso pronto.

---

## 5. O que ainda precisa ser verificado antes de copiar

Copiar o Gasper não é copiar código; é copiar um desenho. Antes de escrever, falta saber:

- **Sorteio verificável:** o Ethereum usa RANDAO, que depende de que pelo menos um
  proponente seja honesto. Vale a pena ou há alternativa mais simples para o estágio atual?
- **Depósito mínimo:** 32 ETH é calibração econômica do Ethereum, não um número com
  significado próprio. O valor da NOVA precisa ser derivado, não copiado.
- **Slashing:** é o que torna o ataque custoso. Sem ele, o Gasper não tem defesa nenhuma.
- **Custo de sincronização:** LMD-GHOST exige que todo validador conheça todos os votos
  recentes. Com o comitê da NOVA isso é barato; com milhares de validadores, não.

Nada disso é decisão. É o que falta medir.
