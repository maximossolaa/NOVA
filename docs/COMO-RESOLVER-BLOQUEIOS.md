# NOVA — Como resolver os três bloqueios

**Data:** 17/12/2026
**Status:** análise de opções. **Nada aqui é decisão.** Cada seção termina com uma
recomendação marcada como recomendação, para o fundador aprovar ou recusar.

Os três bloqueios são: (A) endereço, (B) seleção de validador, (C) autoridade do bloco.

---

## A. Endereço — o bloqueio pequeno e barato

### A.1 O problema real

Hoje `Transaction.sender` é uma `String` no formato `nova:<64 hex>`, derivada de
`SHA-256(ADDRESS_DOMAIN || versão || pubkey)`. Isso funciona para assinar, mas não para
ter estado:

1. **Tamanho variável.** Uma string pode ter qualquer tamanho. Todo mapa de saldos precisa
   validar antes de indexar, ou aceita uma chave de 1 MB.
2. **Comparação de string.** Comparar 64 hex é mais lento e mais fácil de errar (maiúscula
   vs minúscula, prefixo ausente) do que comparar 32 bytes.
3. **Ambiguidade de forma.** `nova:AB...` e `nova:ab...` são strings diferentes e o mesmo
   endereço. Um bug de saldo duplicado nasce aí.
4. **A string não prova nada.** O endereço é um hash; verificar posse exige a pubkey, que
   já vai na `SignedTransaction`. A string é uma camada a mais sem ganho.

### A.2 As opções

**A.2.1 — Manter a string, validar na entrada.**
Custo baixo. Não resolve (1) e (3) de verdade: continua havendo duas representações e o
risco de divergência entre o que foi validado e o que foi indexado.

**A.2.2 — Trocar `String` por `[u8; 32]` no `Transaction`.**
Resolve tudo. Custo: quebra o formato atual, que já está assinado e testado. Exige
migração de todo teste e do codec CBOR. É a mudança certa, mas é irreversível depois que
existir rede.

**A.2.3 — Manter a string no `Transaction`, e usar bytes só no estado.**
O estado indexa por `[u8; 32]` derivado da string na fronteira. Resolve o desempenho, não
resolve a ambiguidade: a normalização continua acontecendo em algum lugar, e agora em dois
lugares.

**A.2.4 — Endereçar por pubkey, sem hash.**
`[u8; 32]` da própria chave. Mais simples de tudo, e a verificação de posse é direta. Custo:
expõe a pubkey de todo mundo sempre, o que é irrelevante para Ed25519 (já é pública por
natureza) mas vira problema quando entrar criptografia pós-quântica — ML-DSA tem chaves de
1.312 bytes ou mais, e aí o endereço precisa voltar a ser um hash.

### A.3 Recomendação (A)

**A.2.2 — `Address` como newtype sobre `[u8; 32]`, com o texto `nova:...` apenas como
representação de exibição.**

O ponto que decide é a agilidade criptográfica: o projeto já registrou que vai precisar
suportar ML-DSA. Endereço que é a pubkey crua (A.2.4) obriga a refazer tudo quando a chave
mudar de tamanho; endereço que é um hash de 32 bytes sobrevive à troca, porque o hash tem
tamanho fixo independente do esquema. A string fica só na UI e na entrada de usuário.

Concretamente:

- `Address([u8; 32])`, com `Display` mostrando `nova:...` e `FromStr` aceitando **apenas**
  minúsculas, com prefixo e comprimento exatos.
- `Transaction.sender`/`recipient` passam a ser `Address`.
- O codec CBOR grava 32 bytes, não string. Menor, e sem ambiguidade.
- Um teste de propriedade: `parse(display(a)) == a` para todo endereço, e o parser recusa
  maiúsculas, prefixo errado e comprimento errado.

**Custo estimado:** uma sessão. Toca `identity.rs`, `signed_transaction.rs`,
`signed_transaction_codec.rs`, `serialization.rs` e os testes.

**Risco se não fizer agora:** cada etapa seguinte (estado, armazenamento, P2P) assenta em
cima do formato errado, e a migração passa a exigir coordenação de rede em vez de um commit.

### A.4 Por que hash, e não a pubkey crua — a comparação com Bitcoin e Ethereum

Bitcoin e Ethereum também usam hash, e é útil saber que a razão deles **não é a mesma**.

| | Bitcoin | Ethereum | NOVA |
|---|---|---|---|
| Endereço | `RIPEMD160(SHA256(pubkey))` | `Keccak256(pubkey)` truncado | `SHA256(domínio ‖ versão ‖ pubkey)` |
| Tamanho | 20 bytes | 20 bytes | **32 bytes** |
| Por que hash | encurtar 65 → 20 bytes para copiar, ditar e imprimir | encurtar 64 → 20 bytes para gerenciar o endereço | **agilidade criptográfica** |

As fontes para os dois primeiros: a razão declarada do Bitcoin é o tamanho — a pubkey não
comprimida tem 65 bytes, e hashear foi a forma de ter um endereço curto o bastante para
circular ([Bitcoin Stack Exchange](https://bitcoin.stackexchange.com/questions/3600/why-are-bitcoin-addresses-hashes-of-public-keys),
[Learn Me a Bitcoin](https://learnmeabitcoin.com/technical/keys/public-key/hash/)). A do
Ethereum é a mesma, e explícita: os 20 bytes são uma escolha de usabilidade
([Ethereum Stack Exchange](https://ethereum.stackexchange.com/questions/56057/why-are-the-last-20-bytes-of-the-public-key-used-as-the-address)).

**O motivo da NOVA é outro, e é mais forte.** Bitcoin e Ethereum nunca precisaram resolver
troca de esquema de assinatura — o ECDSA segue firme nos dois. A NOVA já registrou que vai
precisar suportar ML-DSA (criptografia pós-quântica). Uma chave ML-DSA tem 1.312 bytes ou
mais. Se o endereço for a pubkey crua, a troca de esquema quebra **todo saldo, toda
transação e todo endereço da rede**. Se o endereço for um hash de tamanho fixo, a pubkey
muda e o endereço continua igual: a migração passa a ser local, não uma reescrita do estado.

Ou seja: os dois chegaram a "hashear" por conveniência de 2009 e 2015. A NOVA chega lá por
necessidade de 2026. A conclusão coincide; a justificativa não.

**Onde a NOVA se separa dos dois: 32 bytes em vez de 20.** Os 160 bits de Bitcoin e
Ethereum dão margem de colisão confortável hoje, mas apertada para o horizonte de vida de
uma blockchain — e o argumento a favor de 20 bytes era "cabe melhor na tela", que era
verdade em 2009 e é irrelevante agora (endereço se cola ou se escaneia, não se digita). Não
custa nada ter 256 bits, então tem.

---

## B. Seleção de validador — o bloqueio caro

### B.1 O problema real, sem rodeio

As duas simulações chegaram à mesma conclusão por caminhos diferentes:

| Mecanismo | Por que falhou |
|---|---|
| Teto por instância + custo por instância (Postura III) | Defesa e ataque usam a mesma ferramenta: quem quer mais poder fragmenta, quem quer se defender também. Fragmentar sempre compensa. |
| Identificação opcional com teto agregado (opção 5) | O caminho privado (não declarar + fragmentar) domina o identificado. Fechá-lo exige punir quem não se identifica. |

O padrão comum: **toda tentativa de limitar poder por stake sem identidade cai no mesmo
lugar**, porque a única variável que a rede consegue medir é stake *por instância*, e
instância é grátis de criar.

### B.2 As saídas que existem, com o preço de cada uma

**B.2.1 — Aceitar a concentração e torná-la inútil (o caminho Bitcoin).**
Não limitar stake. Em vez disso, fazer com que ter 33% do poder **não renda nada**: a
única coisa que o poder compra é produzir blocos, e produzir blocos rende a mesma coisa por
unidade de poder, sem ganho de escala. Nenhum mecanismo extra, nenhuma identidade, nenhuma
simulação necessária.

*Preço:* você perde a propriedade que a Postura III queria — a rede fica vulnerável a quem
junta 51%. E perde a diferenciação: "NOVA, como o Bitcoin, mas com Rust" não é uma
proposta.

**B.2.2 — Identificação obrigatória (Postura II).**
Resolve de fato: com identidade verificável, teto agregado é aplicável e o caminho de
fragmentação fecha. É a única das opções que fecha o buraco tecnicamente.

*Preço:* é a Postura II, rejeitada em 17/12/2026. Exige autoridade que concede identidade,
que é exatamente a centralização que o projeto queria evitar. E cria um ponto de censura
obrigatório: quem não é identificado não participa.

**B.2.3 — Prova de trabalho ou de espaço, com stake só como peso secundário.**
A fragmentação deixa de ser grátis porque o custo passa a ser recurso físico (energia,
disco), que não se divide em instâncias sem custo real. Stake vira desempate, não a base.

*Preço:* muda a natureza do projeto. Deixa de ser proof-of-stake. Consome energia (o que
o projeto provavelmente não quer) ou exige prova de espaço com seus próprios problemas.

**B.2.4 — Rotação aleatória verificável com comitê grande.**
Não é uma quinta postura: é um parâmetro que **atenua** qualquer uma das anteriores. Um
comitê de 1.000 em vez de 64 reduz o ganho de fragmentação para algo próximo de zero
estatisticamente, sem resolver o problema estrutural.

*Preço:* comitês grandes custam banda e latência de consenso. E não resolve — só reduz.

**B.2.5 — Não ter conjunto de validadores fixo.**
Todo nó valida tudo; não existe "ser validador". A pergunta "quem tem poder" desaparece.

*Preço:* não escala. É a razão pela qual nenhuma rede grande faz isso.

### B.3 O que eu realmente acho

**Nenhuma dessas opções é boa, e isso não é falha da pesquisa — é o resultado.** O projeto
está tentando construir uma propriedade que **não existe** em proof-of-stake sem
identidade: limite de poder que não seja contornável por quem tem capital.

Vale dizer em voz alta: **stake é capital, e capital se divide.** Qualquer regra expressa em
função do stake por unidade observável será contornada por quem puder criar unidades. Isso
não é um bug de parâmetro; é a natureza do recurso.

### B.4 Recomendação (B)

**Pare de procurar mecanismo. Escolha qual propriedade você quer, e aceite o preço dela.**

A pergunta que decide não é técnica. É:

> **A NOVA quer ser resistente à concentração de capital, ou quer ser sem permissão?**

As duas não cabem juntas. Resistência a concentração exige identidade (B.2.2). Sem
permissão exige aceitar que capital se concentre (B.2.1). Toda tentativa de ter as duas
produziu os dois documentos de reprovação que já existem no repositório.

Minha recomendação, e é só recomendação: **B.2.1 com B.2.4 como mitigação.** Aceitar a
concentração, documentar o limite honestamente, e usar comitê grande e rotação para tornar
o ataque caro na prática sem prometer que é impossível. É a única combinação que não exige
identidade nem energia, e é a única que um usuário pode entender sem um whitepaper.

O que isso custa: **a NOVA deixa de ter "resistência a concentração" como diferencial.** E
aí volta a pergunta que está em aberto desde a revisão técnica: **qual é o diferencial?**

### B.5 Se você escolher B.2.2 (identificação obrigatória)

Não é impossível fazê-la funcionar sem uma empresa no meio. O desenho seria: identidade
como **prova de humanidade com credencial anônima** — o operador prova que é uma pessoa
distinta sem revelar qual, e o protocolo mantém um conjunto de credenciais já usadas para
impedir duas identidades por pessoa. Continua tendo um emissor de credenciais. Não é
descentralizado, é federado. Se o projeto aceitar "federado" como resposta, é o caminho
mais curto para ter a propriedade.

---

## C. Autoridade do bloco — o bloqueio que vem depois de B

Um bloco assinado prova **quem** o fez, não que ele **podia** fazê-lo. A autoridade é o que
o consenso define. Isso significa que a etapa 2 (bloco assinado) pode ser construída agora,
mas a verificação de autoridade fica vazia até B ser decidido.

### C.1 Recomendação (C)

Construir a etapa 2 agora, com a autoridade como **trait explícita** e uma única
implementação provisória (`AcceptAll` em testnet, com nome que denuncie o que é). Isso
permite testar todo o resto sem fingir segurança, e obriga a decisão de B a virar código
num único lugar quando for tomada.

---

## D. Ordem final sugerida

| # | Trabalho | Depende de decisão? |
|---|---|---|
| 1 | Endereço como `[u8; 32]` (A.2.2) | Sim — decisão A |
| 2 | Bloco assinado + trait de autoridade | Não |
| 3 | Estado (saldos e nonce) | Não, depois de 1 |
| 4 | Validação de estado e aplicação atômica | Não |
| 5 | Armazenamento | Não |
| 6 | P2P de blocos | Não |
| 7 | Consenso | Sim — decisão B |

Os itens 1 a 6 somam, na minha estimativa, **o protótipo de rede funcional em testnet**. O
item 7 é o único que a decisão B bloqueia, e ele pode ser adiado sem parar o resto.

Nada nesta página é decisão. As recomendações estão marcadas como tais.
