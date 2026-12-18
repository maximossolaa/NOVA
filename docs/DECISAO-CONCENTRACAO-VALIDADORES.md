# NOVA — Documento de decisão: concentração de validadores e resistência Sybil

**Data:** 17/12/2026
**Status:** documento de decisão. **Decidido em 17/12/2026:** a NOVA adota a **Postura III** como hipótese de trabalho. Ver seção 5.1 e o registro em `DECISIONS.md`.
**Pergunta que ele fecha:** qual postura a NOVA adota como hipótese de trabalho sobre concentração de poder de consenso?
**Por que precisa ser decidido agora:** o simulador pedido em `NOVA-VALIDATOR-CONCENTRATION-SYBIL.md` §6 não tem o que medir enquanto não houver uma postura escolhida. Toda fórmula de peso, todo limite e toda métrica dependem dela.

---

## 1. O que já está aprovado (não reabrir aqui)

| Item | Registro |
|---|---|
| Participação básica ampla, não dependente de riqueza | `DECISIONS.md` — aprovado 16/12/2026 |
| Validar exige critérios técnicos **e** econômicos | `DECISIONS.md` — aprovado 16/12/2026 |
| Patrimônio isolado não dá poder ilimitado de consenso | `DECISIONS.md` — aprovado 16/12/2026 |
| Modelo híbrido (direção C) como direção de desenho | `DECISIONS.md` — aprovado 16/12/2026 |
| Barreira adaptativa (D) | **preferência**, não decisão |

O problema que este documento enfrenta não é "qual modelo": é **a contradição interna** entre "patrimônio não pode comprar poder ilimitado" e "não existe autoridade de identidade em rede permissionless". Toda postura abaixo é uma forma diferente de conviver com essa contradição.

## 2. O fato técnico que limita as opções

A pesquisa do repositório já estabeleceu, com fonte, três coisas:

1. Peso sublinear **por chave** (raiz, log) aumenta o peso agregado quando o stake é dividido: `n·√(S/n) = √(nS) > √S` para `n > 1`. Fragmentar é lucrativo.
2. Reputação isolada não resiste a Sybil: histórico pode ser construído em identidades novas, e quem atribui reputação vira autoridade central.
3. Teto por endereço é contornável por criação de endereços, que é gratuita e não deixa rastro.

**Consequência dura:** qualquer defesa contra concentração exige uma das duas coisas — (a) custo real por identidade, ou (b) capacidade de agregar identidades em "operador". A opção (b) exige identificação, e identificação em rede permissionless é sempre imperfeita, custosa em privacidade, ou ambas.

## 3. As três posturas

### Postura I — Transparência sem barreira

**Ideia:** o protocolo **não tenta** limitar concentração. Conta stake linearmente, deixa o mercado funcionar, e trata descentralização como problema de **medição pública** e norma social, não de código.

- **Como a NOVA cumpriria "patrimônio não dá poder ilimitado":** não cumpriria por regra. Cumpriria apenas pela via indireta de que stake grande é caro de adquirir no mercado aberto e de que a comunidade pode reagir a concentração visível.
- **Custo de ataque:** preço de mercado do stake necessário. Nenhum custo por identidade.
- **Complexidade de implementação:** a mais baixa das três. É essencialmente PoS com bons painéis de métricas (Nakamoto, HHI, Gini, diversidade de provedor/região/cliente).
- **Onde quebra:** exatamente no princípio aprovado. Um fundo com capital suficiente compra 34% e a rede não tem resposta codificada. E a história mostra que delegação concentra: em redes PoS reais, poucos operadores profissionais acumulam a maior parte do stake delegado.
- **Risco jurídico:** o mais baixo. Sem identidade, sem exclusão, sem tratamento diferenciado de participantes.
- **Risco de governança:** o mais alto. Concentração econômica vira concentração política, e a governança comunitária que você quer construir nasce já capturável.

### Postura II — Identidade de operador (permissão parcial)

**Ideia:** validadores declaram e provam uma identidade operacional (entidade, chave de operador, infraestrutura), e o protocolo aplica limites **por operador**, não por chave. Stake de um operador acima do teto não conta para consenso (ou conta com peso reduzido), o que torna a fragmentação inútil.

- **Como cumpriria o princípio aprovado:** diretamente. Nenhum operador, por rico que seja, passa do teto.
- **Custo de ataque:** precisa comprar stake **e** criar operadores independentes verificáveis, cada um com infraestrutura, identidade e exposição. Isso é caro e detectável.
- **Complexidade:** alta. Exige: quem certifica operador, como se contesta, como se revoga, o que impede captura do certificador, e como tratar operador que muda de jurisdição.
- **Onde quebra:** (a) cria uma **autoridade** — o certificador — e essa autoridade é o novo ponto central do sistema, justamente o que o projeto quer evitar; (b) exclui quem não quer ou não pode se identificar, o que é incompatível com "participação ampla e não dependente de riqueza"; (c) conflita de frente com a privacidade opcional.
- **Risco jurídico:** o mais alto. Identificar e certificar operadores aproxima a rede de ser uma instituição regulada, com obrigações de KYC/AML e responsabilidade sobre participantes.
- **Risco de governança:** transfere o problema. Em vez de "quem tem mais moeda manda", passa a ser "quem controla a lista de operadores manda".

### Postura III — Consenso desenhado para que concentração não compense

**Ideia:** não se tenta contar operadores. Desenha-se o consenso para que **ser grande não aumente proporcionalmente o controle**, e para que a fragmentação tenha custo. Ferramentas possíveis, todas a testar:

- **Comitês rotativos** sorteados por época a partir de todos os elegíveis, com tamanho de comitê fixo. Estar fora do comitê é a norma; estar dentro é sorte. Concentração de stake aumenta a **frequência** de seleção, não o poder dentro da rodada.
- **Peso de voto constante dentro do comitê** (1 validador = 1 voto na rodada), o que remove a vantagem direta do tamanho.
- **Custo de entrada por instância** calibrado para tornar a divisão de stake neutra ou desvantajosa: se cada instância custa `c` e rende `r`, dividir em `n` instâncias só compensa se `n·r > n·c + S`, o que impõe um piso econômico à fragmentação.
- **Seleção com aleatoriedade verificável** (semente derivada de dados já acordados, não de uma autoridade) e **rotação de comitê** que impeça captura por permanência.
- **Limite de stake efetivo por validador** (stake acima do teto não rende e não conta): tecnicamente um teto por chave, mas combinado com custo de instância e sorteio, deixa de ser trivialmente contornável.

- **Como cumpriria o princípio aprovado:** indiretamente e de forma resistente a Sybil — não porque identifica operadores, mas porque **não existe ganho proporcional em acumular**.
- **Custo de ataque:** precisa de muitas instâncias com custo real e de sorte repetida, não apenas de capital.
- **Complexidade:** a mais alta das três. Exige análise formal de segurança do sorteio, prova de que o custo de instância realmente morde, e estudo de liveness sob rotação.
- **Onde quebra:** (a) custo de instância alto exclui operadores pequenos, contradizendo "participação ampla"; (b) custo baixo não impede fragmentação; (c) comitês pequenos são capturáveis se a aleatoriedade for enviesável; (d) sorteio com pesos não-lineares pode reintroduzir o problema da divisão se mal calibrado.
- **Risco jurídico:** baixo. Nenhuma identificação exigida.
- **Risco de governança:** o mais baixo das três — não cria autoridade nova.

## 4. Comparação

| Critério | I — Transparência | II — Identidade | III — Consenso |
|---|---|---|---|
| Cumpre "patrimônio não dá poder ilimitado" | Não | Sim | Sim, por via econômica |
| Resiste a Sybil/fragmentação | Não tenta | Sim, por teto agregado | Sim, por custo + sorteio |
| Participação ampla e sem riqueza | Sim | **Não** | Depende da calibração do custo |
| Compatível com privacidade opcional | Sim | **Conflita** | Sim |
| Cria autoridade central nova | Não | **Sim** | Não |
| Complexidade de implementação | Baixa | Alta | **Muito alta** |
| Risco jurídico | Baixo | **Alto** | Baixo |
| Custo de ataque | Só capital | Capital + identidade | Capital + instâncias + sorte |
| Depende de pesquisa inexistente | Não | Não | **Sim** (sorteio, custo, liveness) |

## 5. Decisão registrada

**Decidido pelo fundador em 17/12/2026: Postura III — consenso desenhado para que concentração não compense.**

A decisão está registrada em `docs/DECISIONS.md` com justificativa, alternativas descartadas e itens abertos. As duas condições da recomendação abaixo foram mantidas como limites da decisão, não como sugestão:

1. **É hipótese de trabalho condicionada à simulação.** Se a simulação demonstrar que não existe calibração do custo de instância capaz de impedir a fragmentação sem excluir operadores pequenos, a decisão volta à mesa.
2. **A Postura II permanece descartada como base do consenso.** Pode voltar apenas como mecanismo opcional de certificação de operadores profissionais, nunca como fundamento do consenso.

### 5.1 Registro da recomendação original

**Recomendação (assistente):** Postura III como hipótese de trabalho, com as duas condições acima.

**Por que não a I:** ela é a única que contradiz diretamente um princípio já aprovado por você. Adotá-la seria reescrever a decisão de 16/12, não implementá-la.

**Por que não a II:** o preço é criar o poder central que a NOVA quer impedir. Trocar "quem tem mais moeda manda" por "quem controla a lista manda" não é progresso.

## 6. O que fazer imediatamente depois da decisão

1. Registrar a postura escolhida em `docs/DECISIONS.md`, com data, justificativa e itens abertos.
2. Escrever o simulador com **essa** postura como variável: distribuições de stake, número de instâncias por operador, custo de instância, tamanho de comitê, frequência de rotação, semente auditável.
3. Métricas de saída obrigatórias: Nakamoto, HHI, Gini, poder agregado do mesmo operador após divisão, probabilidade de comitê exceder o limite bizantino, e **quantos operadores pequenos sobrevivem** (métrica de inclusão, não só de concentração).
4. Só depois propor parâmetros numéricos.

## 7. Nota de integridade

A Postura III foi **aprovada pelo fundador em 17/12/2026** e está registrada em `docs/DECISIONS.md`. As seções 1 a 4 e 6 deste documento permanecem análise técnica; a seção 5.1 preserva a recomendação original do assistente para histórico. Nenhum parâmetro numérico, fórmula de sorteio, tamanho de comitê ou valor de custo de instância está aprovado.
