# O que falta você decidir — 18/12/2026

Lista fechada das decisões que **só você pode tomar**, com opções concretas para
cada uma. Não é a lista de tudo que falta no projeto: é a lista do que está
parado **porque espera uma escolha sua**, e não porque falta código.

O que falta de código, e que eu posso fazer sem você decidir nada: `SECURITY.md`,
teste de duplicata no mesmo bloco, teste de recuperação matando o processo,
`cargo audit` no CI, descoberta de pares. Isso não está nesta lista.

---

## A. Decisões que travam o consenso

Sem estas, o Gasper não sai do papel. São números, não código.

### A1. Depósito mínimo para ser validador

Quanto de NOVA alguém precisa travar para entrar no conjunto de validadores.

| Opção | O que significa |
|---|---|
| **1.000 NOVA** | Barreira baixa: muitos validadores pequenos, mais sincronização, mais ruído de votos |
| **32.000 NOVA** | Copia o Ethereum. Testado em produção, mas herda o problema deles: quem tem muito tem muitos validadores |
| **Proporcional ao suprimento** | Ex.: 0,1% do suprimento em circulação. O número cresce com a rede, e um atacante precisa comprar mais com o tempo |

**Minha recomendação: proporcional ao suprimento.** Depósito fixo envelhece — o
que era caro em 2026 é barato em 2036. Proporcional é a única opção que continua
fazendo a pergunta certa: "quanto do bolo você precisa comprar para atacar?".

### A2. Tamanho do conjunto de validadores

| Opção | Efeito |
|---|---|
| **128** | Barato de sincronizar, fácil de testar, concentração maior |
| **512** | Meio do caminho |
| **Sem teto** | Máxima descentralização, custo de LMD-GHOST cresce e ninguém sabe ainda quanto |

**Minha recomendação: começar com 128 e tratar como parâmetro, não como
constante.** Um conjunto pequeno é o único que você consegue testar de verdade
numa testnet. Subir depois é decisão de governança, com dado na mão.

### A3. Parâmetros de slashing

Quanto um validador perde por falha comprovada, e por qual falha.

| Opção | O que significa |
|---|---|
| **Só double-vote e surround-vote** (o mínimo do Casper FFG) | Puni só o que é prova criptográfica de traição. Não pune quem caiu |
| **Acrescentar inatividade** | Pune quem fica offline. Faz a rede mais viva, mas pune quem tem internet ruim — inclusive quem está no Brasil |
| **Proporcional à fração que falhou** | Quanto mais validadores falharam juntos, maior a punição individual |

**Minha recomendação: só double-vote e surround-vote, com valor fixo.** Punir
inatividade é o caminho mais rápido para expulsar operador pequeno e premiar
datacenter — o oposto do que você quer.

### A4. Mecanismo de sorteio verificável (RANDAO)

| Opção | O que significa |
|---|---|
| **RANDAO (o do Ethereum)** | XOR de revelações. Simples, testado, tem o problema conhecido do último revelador |
| **RANDAO + VDF** | Fecha o problema do último revelador, adiciona complexidade e um pressuposto novo |

**Minha recomendação: RANDAO puro.** O ataque do último revelador dá uma
vantagem de uma rodada; VDF troca isso por complexidade que ninguém auditou.

### A5. Épocas e períodos de votação

De quantos em quantos blocos se conta uma época, e quantas épocas até a
finalidade.

**Minha recomendação: copiar os números do Ethereum** (32 slots por época, 2
épocas até justificação, 4 até finalidade) **e mudar só depois de medir.** Não há
nada a ganhar inventando aqui antes de ter uma rede.

---

## B. Decisões que travam a economia

### B1. Existe teto de suprimento?

| Opção | O que significa |
|---|---|
| **Teto fixo** | Número máximo de NOVA que existirá. É a promessa mais forte contra inflação inesperada |
| **Sem teto, emissão decrescente** | Converge para um limite na prática, mas ninguém pode provar o número |
| **Sem teto, taxa constante** | Inflação permanente. Não combina com o que você aprovou |

**Minha recomendação: teto fixo, declarado no protocolo.** É o único que cumpre a
sua própria exigência de "regras contra inflação inesperada" de forma
verificável — não por confiança, por aritmética.

### B2. Qual o tamanho do suprimento?

| Opção | Racional |
|---|---|
| **21.000.000** | Rima com Bitcoin, mas não há razão técnica — e 21M dividido por preço pequeno dá unidade feia |
| **100.000.000** | Número redondo, cabe divisão decimal confortável |
| **1.000.000.000** | Espaço para muitas alocações sem fração estranha |

**Minha recomendação: 100.000.000.** O número em si importa menos que a
divisibilidade; o que importa é que ele seja **fixo e publicado**.

### B3. A curva de emissão

| Opção | O que significa |
|---|---|
| **Metade a cada N anos (halving)** | Simples de explicar, simples de auditar |
| **Decrescente contínua** (ex.: 1/(1+t)) | Suave, sem degrau, mais difícil de explicar |
| **Emissão só até uma data** | Emite tudo cedo e para. Máxima previsibilidade |

**Minha recomendação: halving a cada 4 anos.** Você consegue explicar em uma
frase, e qualquer pessoa consegue verificar o cronograma à mão.

### B4. Para onde vai a emissão?

| Opção | O que significa |
|---|---|
| **100% para validadores** | Simples; recompensa só quem já tem capital |
| **Validadores + reserva de desenvolvimento** | Precisa de controle de tesouraria (que não existe ainda) |
| **Validadores + contribuições úteis** | Precisa de um jeito de medir "útil", que ninguém definiu |

**Minha recomendação: 100% para validadores no início.** Uma reserva sem
tesouraria e sem prestação de contas é o ponto mais fácil de o projeto ser
acusado de captura. Ela pode vir depois, com as regras prontas.

### B5. A alocação da gênese

Hoje o código aloca **todo o suprimento ao produtor único**, porque uma gênese
vazia é recusada. Isso é estado de teste, não distribuição.

| Opção | O que significa |
|---|---|
| **Tudo para você (fundador)** | É o que o código faz hoje. Simples, e indefensável em público |
| **Nada, e o suprimento nasce só da emissão** | Ninguém tem saldo na gênese; o primeiro bloco emite. Exige mudar a regra da gênese |
| **Dividido entre fundador e um fundo declarado** | Precisa que o fundo exista e tenha regra |

**Minha recomendação: a segunda.** Uma moeda que nasce com 100% num endereço é
uma moeda com dono, e o seu diferencial é justamente não depender de confiança.
O preço é mudar `Genesis` para aceitar alocação vazia — trabalho meu, não seu.

---

## C. Decisões que travam o Modelo C

### C1. Quais métricas de desempenho decidem elegibilidade?

| Opção | O que mede | Risco |
|---|---|---|
| **Uptime de votos** | Quantas vezes o validador votou no prazo | Favorece quem tem infraestrutura boa; fácil de medir |
| **Latência de propagação** | Quão rápido o bloco dele chegou | Difícil de medir sem confiar em quem mede |
| **Ambos** | O mais rigoroso | Complexo, e o segundo depende de oráculo |

**Minha recomendação: só uptime de votos.** É o único que a própria rede mede e
qualquer nó verifica — não precisa confiar em ninguém. Latência exige alguém
dizendo "chegou atrasado", e quem diz isso pode mentir.

### C2. Qual limiar torna inelegível?

| Opção | Efeito |
|---|---|
| **95% de votos na janela** | Tolerante; rede instável sobrevive |
| **99%** | Rigoroso; qualquer queda expulsa |
| **Duas janelas seguidas abaixo** | Tolera uma queda isolada |

**Minha recomendação: 95%, com expulsão só após duas janelas seguidas.** Um
validador no Brasil e um na Alemanha não têm a mesma internet, e a regra precisa
saber disso.

---

## D. Decisões de governança

### D1. Como o protocolo muda?

| Opção | O que significa |
|---|---|
| **NIP + quórum de validadores** | Quem tem stake decide. Rápido, e concentra poder em quem tem capital |
| **NIP + revisão de mantenedores + quórum** | Duas barreiras; mais lento, mais seguro |
| **NIP só com revisão pública, sem quórum** | Você decide no fim. Simples agora, indefensável depois |

**Minha recomendação: a segunda.** A primeira dá a quem tem dinheiro o poder de
mudar as regras do jogo; a terceira é o que você já disse que não quer ser.

### D2. Quem controla a reserva de desenvolvimento, se ela existir?

Depende de B4. Se a resposta for "100% para validadores", esta pergunta não
existe ainda.

---

## Ordem que eu sugiro responder

Você não precisa responder tudo. A ordem importa porque cada resposta destrava a
seguinte:

1. **B1 e B2** — existe teto, e quanto. Sem isso não há como calcular depósito
   mínimo nem subsídio.
2. **B3 e B4** — como a emissão desce e para quem vai.
3. **A1** — depósito mínimo, agora que há suprimento.
4. **A2, A5** — tamanho do conjunto e épocas.
5. **A3, A4** — slashing e sorteio.
6. **C1, C2** — métricas e limiar do Modelo C.
7. **B5, D1** — alocação da gênese e governança, que são as mais políticas e as
   menos urgentes para o código.

---

## O que acontece depois de cada resposta

Cada escolha aqui vira uma linha em `docs/DECISIONS.md` com a data, e o código
que depende dela passa a poder ser escrito. Nenhuma delas é irreversível antes de
existir uma rede pública — é justamente por isso que vale decidir agora: depois
da mainnet, cada uma destas vira um fork.
