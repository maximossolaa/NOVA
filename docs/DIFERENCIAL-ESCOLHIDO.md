# NOVA — O diferencial escolhido

**Data:** 17/12/2026
**Status:** a escolha da direção foi feita pelo fundador em 17/12/2026 e está registrada em
[`DECISIONS.md`](DECISIONS.md). **A formulação e o escopo ainda não estão decididos.** Este
documento propõe a formulação para aprovação; onde ele recomenda, a recomendação está
marcada como tal.

**Origem:** [`DIFERENCIAL.md`](DIFERENCIAL.md). O fundador escolheu duas das direções
avaliadas ali e as combinou: a **capacidade de sobreviver** (§3.2 daquele documento) e a
**conformidade barata** (§5).

---

## 1. O que foi escolhido

> **A NOVA existe para quem vai ter que prestar contas — daqui a 10, 30 ou 100 anos — e não
> quer que o registro financeiro da sua vida se perca no caminho.**

Concretamente, duas coisas que se sustentam uma na outra:

1. **O registro sobrevive.** Endereço e saldo que não quebram quando o esquema de assinatura
   muda. Dados que se decodificam estritamente e não mudam de significado entre versões.
2. **O registro serve para prestar contas.** Quem precisa declarar, auditar ou provar o que
   aconteceu consegue fazer isso sem depender da boa vontade de um custodiante.

**Por que as duas juntas, e não uma só:**

- "Sobrevive" sozinho é uma promessa técnica, e ninguém compra uma promessa técnica.
- "Conformidade" sozinha é um produto de software, e um produto de software não precisa de
  blockchain — precisa de um banco de dados bem feito.
- Juntas, elas dizem uma coisa que só uma blockchain pode dizer: **o registro é durável e é
  verificável por quem não confia em ninguém.** É exatamente o que o contador, o auditor e o
  fisco não conseguem fazer com um extrato de exchange.

---

## 2. Por que esta é a escolha certa — três testes

Todo diferencial tem que passar por três testes. Este passa nos três, e quase nenhum outro
passa.

### 2.1 Teste da verdade: a rede controla isso?

| Promessa | A rede controla? |
|---|---|
| "Não há imposto aqui" | **Não.** Imposto é devido pela pessoa, no país dela |
| "É mais rápida que Solana" | Só com hardware caro, que concentra — e Solana já ganhou |
| "É privada por padrão" | Controla, mas o custo regulatório é proibitivo até 2027 |
| **"O registro sobrevive à troca de criptografia"** | **Sim, e já está pago no código** |
| **"O registro é auditável sem confiar em custodiante"** | **Sim, é o que uma blockchain faz** |

### 2.2 Teste do tempo: fica mais valioso ou menos?

- **Velocidade** fica menos valiosa: hardware melhora, e o concorrente também.
- **Privacidade** oscila com a regulação, e hoje está no pior momento.
- **Sobrevivência criptográfica** fica **mais** valiosa a cada ano que passa, porque a
  migração pós-quântica se aproxima e ninguém migrou ainda.
- **Conformidade** fica mais valiosa: a regulação só aumenta em número e em detalhe.

Um diferencial que fica mais valioso com o tempo é o único que dá tempo de construir.

### 2.3 Teste do concorrente: por que não usar o que já existe?

**"Por que não usar o Ethereum?"** Porque o endereço do Ethereum é derivado de uma chave
ECDSA, e migrar para pós-quântico exige quebrar ou manter duas representações. A NOVA já
nasceu com endereço de tamanho fixo e hash, então a chave muda e o endereço não.

**"Por que não usar um banco de dados com assinatura?"** Porque quem audita precisa poder
verificar sem confiar no dono do banco. É a definição de blockchain, e é o único argumento
que justifica a existência de uma.

**"Por que não usar o Bitcoin?"** Porque o Bitcoin não tem finalidade explícita nem
capacidade de expressar as regras que uma auditoria exige — e o script dele não foi feito
para isso.

---

## 3. O que isso implica no protocolo — e o que ainda não é

Esta seção é a mais importante para não virar marketing: o que o diferencial **obriga** a
construir, e o que ele **não** decide.

### 3.1 Obriga

| Consequência | Onde aparece |
|---|---|
| Endereço de tamanho fixo, independente do esquema de assinatura | **Feito** (`identity.rs`) |
| Versionamento explícito de esquema em todo dado persistido | Em parte (`SCHEMA_VERSION` no CBOR) |
| Migração de algoritmo planejada desde o início, com período de coexistência | **Falta** — é a próxima NIP |
| Decodificação estrita e canônica, para que o significado não mude entre versões | **Feito** (`serialization.rs`) |
| Recibos verificáveis por terceiros sem acesso a chave privada | **Falta** — é o que a conformidade exige |
| Histórico consultável por intervalo de tempo e por endereço, sem confiar em índice de terceiro | **Falta** — depende de estado e armazenamento |

### 3.2 Não decide

- Consenso: já decidido (Gasper), e este diferencial não o altera.
- Privacidade: **não é** "privacidade por padrão". O diferencial de conformidade exige o
  oposto — seletividade, não anonimato total. Isso é coerente com o que já está registrado
  no README como "privacidade opcional".
- Velocidade: irrelevante para este diferencial. Se for lento, não serve.
- Emissão, taxas e reserva: independentes.

---

## 4. O risco desta escolha, dito em voz alta

### 4.1 O risco de produto: é um público que compra depois de entender

Quem compra "conformidade barata" é contador, auditor, tesouraria, empresa. Esse público
**não compra emoção**, compra demonstração. Não vai haver comunidade barulhenta, não vai
haver hype, e o crescimento é lento por definição.

Para uma rede nova com um fundador, isso pode ser bom (dá tempo) ou fatal (ninguém descobre
que existe). Não há como saber antes.

### 4.2 O risco técnico: conformidade é um produto, não um protocolo

Este é o risco real, e ele precisa ser encarado.

**Prova de reservas, recibos e relatórios são coisas que se constroem em cima do protocolo,
não no protocolo.** Se a NOVA colocar as regras de relatório dentro do consenso, ela congela
a regulação de 2026 dentro da camada que precisa durar 100 anos — e a regulação de 2050 vai
ser diferente.

**A separação correta:**

| Camada | O que vive nela | Muda quanto |
|---|---|---|
| Protocolo | endereço, assinatura, bloco, estado, verificação | quase nunca |
| Esquema de dados | formato de recibo, campos de relatório | por versão, com compatibilidade |
| Aplicação | como o contador consulta, como o relatório é gerado | sempre |

**Recomendação:** o protocolo entrega as **primitivas** (histórico verificável, recibo
assinado, prova de inclusão). A conformidade é construída em cima, por terceiros, e a NOVA
apenas garante que dá para construir.

### 4.3 O risco de honestidade: 30 anos é uma promessa grande

"Durar 100 anos" não é algo que se projeta — é algo que acontece ou não. O que se projeta é
**não ter impedimento estrutural para durar**: sem autoridade central que morra com o
fundador, sem parâmetro que dependa de hardware específico, sem formato que exija reescrita.

**Recomendação de linguagem:** nunca dizer "vai durar 100 anos". Dizer **"não tem nada no
desenho que impeça durar"**. A diferença é a diferença entre promessa e engenharia.

---

## 5. A frase, para aprovação

Uma frase que se entende em cinco segundos, e que é verdadeira:

> **A NOVA é a blockchain desenhada para que o registro financeiro de hoje ainda possa ser
> auditado daqui a 100 anos — e para que quem precisa prestar contas possa provar tudo sem
> depender de nenhum custodiante.**

E a versão curta, para o README:

> **Registro que sobrevive e que se prova.**

---

## 6. O que fica decidido, e o que continua aberto

**Decidido pelo fundador em 17/12/2026:** a direção é a combinação de sobrevivência
criptográfica com conformidade verificável. Não é velocidade, não é privacidade por padrão,
não é isenção fiscal.

**Aberto:**

1. Aprovar ou não a formulação da §5.
2. A §4.2: a conformidade fica **fora** do protocolo (recomendação) ou dentro?
3. Qual é a primeira peça concreta: migração de algoritmo (sobrevivência) ou recibo
   verificável (conformidade)?
4. A §4.1: o projeto aceita crescimento lento e público técnico?
