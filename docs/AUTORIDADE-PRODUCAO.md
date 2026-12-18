# NOVA — Autoridade de produção: como sair do produtor único

**Data:** 17/12/2026
**Status:** análise e recomendação. A §6 é **recomendação**, não decisão. Nada aqui está
registrado em [`DECISIONS.md`](DECISIONS.md) até que o fundador decida.

**A pergunta que este documento responde:** o consenso aprovado é Gasper (peso por stake).
Mas Gasper não existe no código — existe `BlockAuthority`, e hoje a única implementação
real é `SingleProducerAuthority`: um produtor fixo. Como a NOVA sai disso?

A sugestão levantada foi *"fazer PoW no início e depois migrar para PoS, como o Ethereum"*.
Este documento examina essa rota com seriedade, porque o instinto por trás dela está certo,
e conclui que a ferramenta está errada para o problema.

---

## 1. O que o Ethereum fez de verdade, e por que deu certo

O Merge (setembro de 2022) foi a troca de PoW por PoS numa rede com:

| O que havia | Por que importava |
|---|---|
| Dez anos de história | O estado tinha que ser preservado, e foi: o Merge não mudou uma conta |
| Milhares de miners reais | Gente que tinha comprado hardware esperando continuar minerando |
| Um fork minoritário explícito | `ETHPoW` existiu, e é a prova de que a divergência era possível |
| Instituições coordenadoras | Fundação, clientes independentes, um processo público de decisão |
| Uma comunidade grande o bastante para discordar em voz alta | Sem isso, a migração teria sido um anúncio, não uma negociação |

O Merge funcionou porque havia algo de que **migrar** significava algo, e porque havia gente
com poder de dizer não.

---

## 2. Por que a mesma rota não serve para a NOVA

### 2.1 Não há o que migrar

A NOVA não tem PoW hoje. "Fazer PoW no início e migrar depois" não é uma migração de um
estado existente: é construir um mecanismo inteiro para depois descartá-lo. O custo é pago
duas vezes — uma para construir, outra para remover — e a rede fica com a dívida do
primeiro durante todo o período em que ele existir.

### 2.2 PoW exige um segundo caminho de validação, e isso é o problema caro

O hash de bloco da NOVA é Blake3/SHA-256 sobre o header, e é **rápido de propósito**: é
identidade, não trabalho. PoW precisa do oposto — um hash lento e resistente a ASIC, senão
GPUs dominam no primeiro dia. Adotar PoW significa acrescentar:

- um segundo algoritmo de hash, com a sua própria resistência a hardware;
- um alvo de dificuldade e uma regra de reajuste;
- um cálculo de trabalho acumulado para escolher a cadeia;
- **e, em toda validação, um ramo por altura**: "antes de H, um bloco é válido se tem prova
  de trabalho; depois de H, se tem assinatura de validador".

O último item é o perigoso. Ele faz a regra de validade de um bloco depender da altura, o
que significa que **um nó que não sabe a altura não sabe o que é um bloco válido**. Duas
implementações que discordem de um byte na fronteira divergem permanentemente. Numa rede
com mil nós e uma década de história, isso é um incidente caro e recuperável. Numa rede
com três nós e três meses, é uma divisão definitiva.

### 2.3 PoW não responde a pergunta que a NOVA está tentando responder

O motivo real de querer PoW é: *"não quero lançar uma rede onde só eu decido"*. PoW não
resolve isso — ele troca **quem tem permissão** por **quem tem hardware**.

No primeiro mês, com três mineradores, o poder é dos três. Depois, a economia de escala
concentra em pools — não por desenho, mas porque mineração tem retorno crescente de capital,
exatamente como o stake. A diferença é que no PoW a concentração vem acompanhada de consumo
de energia e de uma migração futura obrigatória.

O Bitcoin não resolveu "quem manda" com PoW. Ele resolveu com **não ter ninguém cuja
permissão seja necessária** — e isso a NOVA não pode copiar sem copiar também a ausência de
finalidade e a ausência de slashing, que foram justamente o que a decisão de 17/12 escolheu
ter.

### 2.4 O momento político é o pior possível

Uma migração de consenso se negocia com quem já está investido no consenso antigo. Na NOVA
não existe ninguém investido — o que parece uma vantagem e é uma armadilha: **não há ninguém
para dar legitimidade à migração**. Uma mudança de regra feita pelo fundador sozinho, numa
rede onde o fundador é o único produtor, não é uma migração. É uma atualização de software
com um nome mais bonito.

---

## 3. O que a NOVA já tem, e que resolve o mesmo problema sem PoW

`BlockAuthority` é a fronteira. `SingleProducerAuthority` é uma implementação; nada no resto
do código sabe que ela existe. `Node` e `validate_block` recebem `&A` e chamam
`authorize`. Trocar a autoridade não exige tocar em hash, formato de bloco, store, relay ou
mensagens.

Isso significa que a pergunta certa não é *"que mecanismo de mineração usar no início"*, e
sim: **quais implementações de `BlockAuthority` existem, em que ordem, e o que cada uma
declara sobre si mesma?**

---

## 4. As três rotas, com o que cada uma custa

| | PoW → PoS | Produtor único → federado → Gasper | Produtor único direto para Gasper |
|---|---|---|---|
| Código novo antes de existir rede | 1 algoritmo de hash, dificuldade, retarget, trabalho acumulado, 2 caminhos de validação | 1 autoridade multifirma | 1 autoridade de stake (Gasper completo) |
| Código descartado depois | tudo o de cima | a multifirma | nada |
| A rede é segura no início | não (3 mineradores = 3 donos) | não, e **diz isso** | não (poucos validadores) |
| Testa o protocolo contra alguém que discorda | sim, a partir do primeiro minerador externo | sim, a partir do segundo operador | sim, a partir do segundo validador |
| Risco de divisão permanente | **alto** (fronteira de altura) | baixo | baixo |
| Exige decisão política pendente | não | não | **sim**: depósito, slashing, sorteio |
| Preserva a história e o estado | exige cuidado explícito | não muda formato de bloco | não muda formato de bloco |

**A coluna do meio é a única que pode começar hoje.** Ela não depende de nenhuma das
decisões pendentes do Gasper (depósito mínimo, parâmetros de slashing, RANDAO, tamanho do
conjunto de validadores), e não cria formato de bloco novo.

---

## 5. A multifirma não é um consenso, e precisa dizer isso

Uma autoridade `k-de-n` (por exemplo, 2-de-3) é uma melhoria real e limitada:

**O que ela resolve:** o fundador deixa de decidir sozinho. Produzir um bloco passa a exigir
duas chaves que ele não controla, e o nó passa a verificar isso de forma independente.

**O que ela NÃO resolve:**

- **Não há finalidade.** Não existe 2/3 de stake a confirmar nada. Um bloco assinado por 2
  de 3 é *recente*, não *final*.
- **Não há escolha de cadeia.** `ForkPolicy::Refuse` continua sendo a política. Duas
  multifirmas discordando é uma divisão que o protocolo não sabe resolver.
- **Não há slashing.** Um operador que assina duas cadeias não perde nada, porque não há
  nada a perder.
- **Não escala além de um punhado de operadores.** Multifirma não é um mecanismo de
  consenso; é um mecanismo de permissão compartilhada.

O nome importa. Chamar isso de "consenso" é o mesmo erro que a Postura III cometeu em outro
registro: dar a um mecanismo o nome de uma propriedade que ele não tem. O documento que a
acompanhar deve dizer, na primeira linha, que é **federado e provisório**.

---

## 6. Recomendação

**Não adotar PoW.** A razão não é ideológica nem de segurança: é que o custo é pago duas
vezes e a parte paga fica sendo um segundo caminho de validação indexado por altura, que é
exatamente a peça que produz divisões permanentes quando duas implementações discordam.

**A sequência que recomendo:**

1. **Hoje:** manter `SingleProducerAuthority`, com o nome honesto. A documentação já diz
   que é provisório; o README e o roadmap devem dizer que a rede, nesta fase, é de um
   operador só e não é segura contra ele.

2. **Próximo passo de código:** implementar `MultisigAuthority` (k-de-n) sobre as chaves
   de `SignedBlock`. É pequena, não toca em formato de bloco, e é a primeira vez que o
   protocolo é testado contra um operador que pode recusar. É também o primeiro item que
   **realmente** exige que exista uma segunda pessoa na NOVA — e é aí que a pergunta
   *"para quem a NOVA existe"* deixa de ser filosófica e passa a ser operacional.

3. **Depois:** Gasper com depósito, quando as decisões pendentes estiverem tomadas. A
   migração é de **permissão para stake**, e o caminho de validação de bloco continua sendo
   um só: assinatura de autoridade, com a autoridade mudando de implementação. Nenhum
   bloco antigo muda de significado.

**O que isso custa:** a NOVA fica mais tempo sem finalidade do que ficaria com PoW? Não —
com PoW ela também não teria finalidade. Fica mais tempo sem segurança contra o fundador? Só
até o passo 2, que é curto. O que se ganha é que a rede passa a existir mais cedo, com mais
gente, e nenhuma dessas pessoas precisa comprar hardware.

---

## 7. O que este documento não decide

- Se haverá PoW algum dia. A análise diz que não vale a pena; não diz que é proibido.
- O `k` e o `n` da multifirma.
- Quem são os outros operadores.
- Qualquer parâmetro do Gasper.

Nada nesta página é decisão.
