# Parâmetros econômicos e de consenso — decididos em 18/12/2026

Este documento registra as decisões que o fundador tomou em 18/12/2026 ao aceitar
todas as recomendações de [`DECISOES-PENDENTES-ENQUETE.md`](DECISOES-PENDENTES-ENQUETE.md).
Cada linha aqui é uma decisão, não uma proposta: a partir daqui, o código pode
depender dela.

O que este documento **não** é: uma especificação final. Antes de existir uma
mainnet, cada parâmetro pode mudar por decisão registrada. Depois, cada um vira um
fork — e é por isso que vale decidir agora, com o número escrito.

---

## 1. Suprimento

| Parâmetro | Valor decidido |
|---|---|
| Teto de suprimento | **100.000.000 NOVA** (fixo, no protocolo) |
| Unidade mínima | a definir quando a representação decimal for escolhida |
| Suprimento na gênese | **0** — a moeda nasce só da emissão |

**Por que teto fixo:** é a única forma de cumprir "regras contra inflação
inesperada" de maneira verificável. Uma promessa de "emissão decrescente" depende
de confiar em quem promete; um teto escrito no protocolo depende de aritmética.

**Por que a gênese nasce vazia:** uma moeda que nasce com 100% do suprimento num
endereço é uma moeda com dono. O diferencial da NOVA é não depender de confiança,
e isso começa no bloco zero. O custo é que a regra "gênese precisa alocar algo"
tem de ser removida do código — está registrado como consequência em §7.

## 2. Emissão

| Parâmetro | Valor decidido |
|---|---|
| Curva | **halving a cada 4 anos** |
| Destino | **100% para os validadores** |
| Reserva de desenvolvimento | **não existe nesta etapa** |
| Subsídio por bloco | derivado do cronograma de halving (§2.1) |

**Por que halving:** qualquer pessoa consegue verificar o cronograma à mão, sem
software. Curvas contínuas são mais elegantes e menos auditáveis.

**Por que 100% para validadores:** uma reserva sem tesouraria e sem prestação de
contas é o ponto mais fácil de o projeto ser acusado de captura. Ela pode existir
depois, com as regras de controle prontas — e o teto fixo garante que criá-la
depois exigirá uma decisão explícita, não sobra de emissão.

### 2.1 Cronograma

Com teto de 100.000.000 e halving de 4 anos, a emissão total converge para o teto.
A repartição exata por era (quantos NOVA por era, e portanto o subsídio por bloco)
depende de duas coisas que ainda não existem: a duração do bloco e o número de
blocos por era. O que fica decidido aqui é a **forma** da curva e o **destino**;
o valor absoluto por bloco é calculado quando o tempo de bloco for decidido, e não
pode ser escolhido de forma a que a soma ultrapasse 100.000.000.

## 3. Validação

| Parâmetro | Valor decidido |
|---|---|
| Depósito mínimo | **proporcional ao suprimento** (não fixo em NOVA) |
| Tamanho do conjunto de validadores | **128**, como parâmetro de rede, não constante |
| Slashing | **só double-vote e surround-vote**, valor fixo |
| Inatividade punida? | **não** |
| Sorteio | **RANDAO** (sem VDF) |
| Épocas | 32 slots por época, justificação em 2 épocas, finalidade em 4 |

**Por que depósito proporcional:** depósito fixo envelhece — o que era caro em
2026 é barato em 2036. Proporcional mantém a pergunta certa: quanto do bolo um
atacante precisa comprar para atacar? A proporção exata (ex.: 0,1% do suprimento
em circulação) é um parâmetro de rede a calibrar na testnet, e o mecanismo já
existe: [`Genesis::validate`](../crates/nova-core/src/genesis.rs) recebe o teto
como argumento em vez de guardá-lo.

**Por que 128 e não "sem teto":** é o único tamanho que se consegue testar de
verdade numa testnet pública. Um conjunto sem teto tem custo de sincronização de
LMD-GHOST que ninguém mediu ainda. Subir o número depois é decisão de governança
com dado na mão — por isso ele é parâmetro, não constante.

**Por que não punir inatividade:** punir quem fica offline pune quem tem internet
ruim, inclusive quem está no Brasil, e premia datacenter. Isso é o oposto do que a
NOVA quer. Double-vote e surround-vote são as duas únicas falhas que são prova
criptográfica de traição, e por isso as únicas que merecem punição automática.

**Por que RANDAO puro:** o ataque do último revelador dá uma vantagem de uma
rodada. Um VDF troca essa vantagem por complexidade que ninguém auditou. A
vantagem de uma rodada é um risco conhecido; complexidade não auditada é um risco
desconhecido.

**Por que copiar os números do Ethereum nas épocas:** não há nada a ganhar
inventando aqui antes de existir uma rede. Os números deles foram testados em
produção com dinheiro real. Mudar depois de medir é mais fácil do que defender
agora um número inventado.

## 4. Modelo C (elegibilidade de validador)

| Parâmetro | Valor decidido |
|---|---|
| Métrica | **só uptime de votos** |
| Limiar | **95%** de votos na janela |
| Expulsão | só após **duas janelas seguidas** abaixo do limiar |

**Por que só uptime:** é a única métrica que a própria rede mede e qualquer nó
verifica, sem confiar em ninguém. Latência de propagação exige um oráculo dizendo
"chegou atrasado", e quem diz isso pode mentir — uma métrica que depende de
confiança não pode ser a base de elegibilidade de uma rede que vende justamente
não depender de confiança.

**Por que 95% e duas janelas:** um validador no Brasil e um na Alemanha não têm a
mesma internet. Uma queda isolada não pode expulsar ninguém; duas seguidas é
padrão, não acidente.

## 5. Governança

| Parâmetro | Valor decidido |
|---|---|
| Processo de mudança | **NIP + revisão de mantenedores + quórum de validadores** |
| Reserva de desenvolvimento | não existe (§2) — logo D2 não se aplica ainda |

**Por que duas barreiras:** quórum sozinho dá a quem tem dinheiro o poder de mudar
as regras do jogo. Revisão pública sozinha é o que o fundador já disse que não
quer ser. As duas juntas custam velocidade e é o preço da legibilidade.

## 6. Taxas e pagamentos

| Parâmetro | Valor decidido |
|---|---|
| Taxa por transação | **proporcional ao tamanho da transação**, com piso |
| Quem recebe a taxa | **o produtor do bloco** |
| Taxa queimada | **não** nesta etapa |
| Pagamento | **endereço único, sem identificador de fatura no protocolo** |

**Por que taxa por tamanho:** o custo real de uma transação para a rede é o espaço
que ela ocupa, não o valor que ela move. Cobrar por valor pune quem paga contas e
não pune quem faz spam com valor mínimo.

**Por que o produtor recebe:** é o único destinatário que não exige tesouraria nem
lista de beneficiários. E alinha o interesse de quem produz blocos com o de quem
quer que o bloco seja pequeno.

**Por que não queimar:** queimar reduz o suprimento e transforma o teto fixo numa
meta móvel — ninguém consegue mais dizer quantas NOVA existirão. Se a queima for
adotada depois, o teto precisa ser reescrito junto.

**Por que pagamento sem identificador de fatura:** um campo de fatura no protocolo
é um campo que todo mundo é obrigado a carregar e que vaza informação comercial
para a cadeia inteira. Fatura pertence à camada de aplicação; o protocolo move
valor.

## 7. Consequências no código

Estas são as mudanças que as decisões acima exigem, e que **ainda não estão
feitas**:

1. **Gênese vazia.** `GenesisError::Empty` recusa uma gênese que não aloca nada.
   Com suprimento inicial zero, a gênese legítima é exatamente essa. A regra sai.
2. **Emissão.** Não existe código de emissão. O subsídio por bloco é trabalho a
   fazer, e depende do tempo de bloco (§2.1).
3. **Taxa.** Não existe campo de taxa em `Transaction`. Uma taxa muda o estado —
   precisa ser decidida antes do formato da transação ser congelado.
4. **Depósito mínimo.** Não existe conceito de stake. Vem com o consenso (§3).
5. **Carteira.** Não existe. É o próximo item de trabalho.

## 8. O que continua em aberto

- **Tempo de bloco** — sem ele, o subsídio por bloco de §2.1 não tem valor.
- **Proporção exata do depósito mínimo** (§3) — calibrar na testnet.
- **Representação decimal** da unidade mínima (§1).
- **Descoberta de pares** — a tomada existe, a lista de sementes não.
- **Consenso Gasper em si** — os parâmetros estão decididos; o mecanismo não está
  escrito.

---

## 9. Decisões de 18/12/2026 — segunda leva

Aceitas todas as recomendações de `DECISOES-PENDENTES-ENQUETE.md` §"Grupo 1".

| Parâmetro | Valor decidido |
|---|---|
| Tempo de bloco | **12 segundos** |
| Piso da taxa | **1 unidade mínima** (constante `MINIMUM_FEE`) |
| Depósito mínimo de validador | **0,1% do suprimento em circulação** |
| Unidade mínima | **8 casas decimais** |
| Quem entra na primeira testnet | **o fundador + 2 a 3 operadores conhecidos**, por convite |

**Por que 12 segundos:** é o tempo testado em produção com dinheiro real, e
tolera latência de internet doméstica. 6 segundos gera forks demais para uma
testnet pequena; 30 segundos faz a confirmação parecer travada.

**Por que o piso é 1 unidade mínima:** o piso é anti-spam, não receita. Com 8
casas decimais, 1 unidade é a menor quantia representável, então nenhum pagamento
legítimo fica caro por causa dele. A parte proporcional ao tamanho é a taxa que o
remetente escolhe.

**Por que 0,1% do suprimento:** com teto de 100.000.000, isso é 100.000 NOVA no
lançamento. Baixo o bastante para um operador pequeno entrar, alto o bastante
para um atacante precisar comprar 0,1% do bolo por cada validador.

**Por que 8 casas:** cabe com folga em `u128` mesmo com o teto de 100.000.000, e
nenhuma transação real precisa de 18 casas — 18 só existe no Ethereum por causa
do EVM, que a NOVA não tem.

**Por que testnet por convite:** rede aberta sem consenso escrito não testa nada
além de bugs de rede. Com 2 a 3 operadores conhecidos, uma falha de consenso é
diagnosticável; com estranhos, vira ruído.

### Consequência imediata

Com o tempo de bloco decidido, o subsídio por bloco de §2.1 deixa de estar em
aberto: são **2.628.000 blocos por era de 4 anos** (12 s × 2.628.000 = 31.536.000 s
= 365 dias). A repartição exata por era ainda depende de a soma convergir para o
teto, o que é aritmética a fechar junto com o código de emissão.
