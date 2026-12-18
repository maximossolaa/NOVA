# NOVA — Identificação opcional de operador (opção 5)

**Status:** em especificação. **Nenhum parâmetro aqui é decisão de protocolo.** O que
está decidido é apenas isto: o fundador decidiu em 17/12/2026 **continuar investigando
esta opção**, depois que a simulação reprovou o mecanismo de teto por instância
(`SIMULADOR-CONCENTRACAO-RESULTADOS.md`). O resto é proposta a testar.

**Origem:** `SIMULADOR-CONCENTRACAO-RESULTADOS.md` §6, item 5.

---

## 1. A ideia em uma frase

O operador escolhe entre dois regimes. Quem se identifica ao protocolo recebe **teto
agregado**; quem não se identifica fica com **teto por instância**. Ninguém é obrigado a
se identificar, e ninguém ganha poder por esconder que tem várias instâncias.

O ponto que faz isso funcionar — se funcionar — é que **os dois regimes dão exatamente o
mesmo poder a um operador honesto**. Identificar-se não rende mais poder: rende a
*mesma* quantidade de poder com *menos* instâncias. A identificação compra conveniência,
não poder.

---

## 2. Por que a opção 5 e não as outras

O resultado da simulação foi: teto por instância pune a posse, não a divisão. Quem tem
mais stake que o teto perde peso — e recupera esse peso fragmentando. A defesa e o
ataque usam o mesmo mecanismo.

As saídas possíveis, revisitadas:

| Opção | O que exige | Por que está na mesa ou não |
|---|---|---|
| Peso por operador | Saber que duas instâncias são o mesmo dono | É a Postura II pura, rejeitada por criar autoridade central |
| Teto agregado verificável sem identidade | Prova criptográfica de independência | Problema em aberto; não existe construção conhecida e testada |
| Aceitar fragmentação e atacar por rotação | Abandonar o teto de peso | Muda a pergunta; não testado |
| **Identificação opcional (esta)** | Que o regime identificado seja **igualmente lucrativo**, não mais | É a única que preserva privacidade opcional e cria incentivo sem obrigação |

A diferença crucial em relação à Postura II: lá, identificação era **condição para
participar do consenso** — quem não se identificasse ficava fora, e havia uma autoridade
certificando. Aqui, identificação é **condição para escolher um regime de teto**. O
protocolo não certifica ninguém; ele só precisa verificar que as instâncias declaradas
pertencem ao mesmo conjunto, sem saber de quem é o conjunto.

---

## 3. Como o protocolo sabe que duas instâncias são o mesmo operador

Este é o ponto técnico central e o mais frágil da proposta.

**Requisito:** o protocolo precisa agrupar instâncias sem aprender a identidade do
operador. Se a solução exigir um registro público de "operador X = instâncias A, B, C",
a privacidade opcional morre e a Postura II volta pela porta dos fundos.

Três famílias de solução, nenhuma escolhida:

### 3.1 Chave de operador (mais simples)

O operador gera uma chave de agrupamento. Cada instância é assinada por essa chave. O
protocolo vê "estas três instâncias compartilham uma chave" e aplica o teto agregado.

- **Problema:** a chave é um identificador estável e público. Vira um pseudônimo
  persistente. Não é a identidade civil, mas é rastreável — e um operador que queira
  fragmentar simplesmente usa **duas** chaves de agrupamento diferentes.
- **Consequência:** não resolve nada sozinho. É a versão "teto agregado voluntário", e
  voluntário não resiste a quem quer atacar.

### 3.2 Prova de conhecimento zero de que as instâncias são independentes

O operador prova que controla instâncias distintas sem revelar quais.

- **Problema:** "independente" não é um predicado verificável. Provar que duas chaves
  não pertencem à mesma pessoa é provar uma negativa — não existe.
- **Consequência:** descartada como está. Só funciona invertida: provar que pertencem
  ao mesmo dono, que é 3.1.

### 3.3 Compromisso criptográfico com penalidade por mentira

O operador publica um compromisso com o conjunto das suas instâncias e aposta stake
contra a possibilidade de ser pego controlando instâncias que não declarou.

- **Problema:** como pegar? Só há evidência se o próprio operador a produzir, ou se uma
  instância não declarada votar de forma coordenada com as declaradas — e coordenação é
  indistinguível de coincidência.
- **Consequência:** não é verificável na prática. Depende de detecção que não existe.

### 3.4 Onde isso deixa a opção 5

**Sem uma construção de 3.1 que resista à criação de múltiplas chaves de agrupamento, a
opção 5 não entrega o que promete.** Ela reduz o custo de manter muitas instâncias para
quem coopera, mas não impede o atacante de ignorar o regime identificado e fragmentar
como hoje.

Isso é uma conclusão forte e desagradável, e é a primeira coisa a testar. Se estiver
certa, a opção 5 morre igual à Postura III — por outro motivo.

---

## 4. Desenho mínimo a simular (antes de qualquer adoção)

A simulação da Postura III falhou por um motivo estrutural que só apareceu nos números.
Não vou repetir o erro de especificar antes de medir. O que segue é o **mínimo a
implementar** para decidir se a opção 5 merece ir adiante.

### 4.1 Parâmetro novo: custo de saída do regime

`c_id` — custo (em stake apostado, não em taxa) de manter um agrupamento identificado.
Se o operador mentir sobre o conjunto, perde `c_id`. Sem esse custo, a identificação é
gratuita e o atacante cria agrupamentos falsos à vontade.

### 4.2 Regimes

| Regime | Teto aplicado | Quem escolhe |
|---|---|---|
| Identificado | `min(S_agregado, T)` sobre o conjunto declarado | Operador que aposta `c_id` |
| Não identificado | `min(s_instância, T)` por instância | Padrão, sem aposta |

### 4.3 Critérios de aprovação (os quatro da especificação anterior, mais um)

1. `alavancagem(atacante) ≤ 1,0` para todo α e todo n — fragmentar não compensa;
2. `Nakamoto ≥ 10` com α = 0,33;
3. `sobrevivência dos pequenos ≥ 80%`;
4. `lucro(atacante) ≤ lucro` de um operador honesto com o mesmo stake;
5. **novo:** `lucro(identificado) ≈ lucro(não identificado)` para o mesmo stake — se o
   regime identificado pagar mais, a identificação vira obrigação de fato, e a
   privacidade opcional é uma ficção.

O critério 5 é o que separa esta proposta da Postura II. Se ele falhar, não importa o
resto.

### 4.4 Cenários do atacante a incluir

- cria `k` agrupamentos falsos e paga `k × c_id`;
- declara um agrupamento verdadeiro **e** mantém instâncias fora dele;
- escolhe o regime que maximiza o lucro, não o que parece honesto.

---

## 5. Perguntas em aberto, em ordem de risco

1. **Como agrupar instâncias sem identificador estável?** (bloqueia tudo — §3)
2. **Qual o custo `c_id` que torna a mentira inviável sem excluir operador pequeno?**
3. **Um operador pequeno consegue pagar `c_id`?** Se não, o regime identificado vira
   privilégio de operador grande e a inclusão piora.
4. **A identificação opcional cria pressão social para se identificar?** "Quem não se
   identifica está escondendo algo" é exatamente a norma que a privacidade opcional
   queria evitar.
5. **O que acontece com quem se identifica e depois quer sair?** Migrar de regime com
   stake em jogo precisa de regra.

---

## 6. Recomendação

**Não adotar nada.** Especificar o mínimo da §4, implementar no simulador, rodar, e
decidir com números — como foi feito com a Postura III.

Antes disso, resolver a §3.1: se não houver mecanismo de agrupamento que resista a
múltiplos agrupamentos, a opção 5 não tem como funcionar e não vale gastar a simulação.
Esse é o teste barato que vem primeiro.

Nada nesta página é decisão. A única decisão tomada é continuar investigando.

---

## 7. Resultado da simulação (17/12/2026)

Implementação: `sim/opcao5.ts` e `sim/src/regimes.ts`. Semente `20261217`, 200 operadores
honestos, comitê de 64, 1.500 rodadas, stake do sujeito 33%, teto por instância 1%.

A comparação é sempre **a stake igual**: um operador honesto com os mesmos 33% do stake,
declarando ou não. Comparar stakes diferentes mediria o stake, não o regime.

### 7.1 Os dois critérios falham em todos os cenários

| Teto agregado | Poder do honesto identificado | Poder do honesto privado | Poder do atacante privado |
|---|---|---|---|
| 2% | 2,1% | 11,2% | **33,2%** |
| 5% | 5,1% | 11,2% | **33,2%** |
| 10% | 9,8% | 11,2% | **33,2%** |

- **Critério 1 (fragmentar não compensa): FALHA.** O atacante que simplesmente **não
  declara** e fragmenta em 100 instâncias mantém 33,2% de poder — exatamente o seu
  capital, e mais do que qualquer configuração identificada.
- **Critério 5 (identificar não rende mais poder): FALHA, ao contrário.** Identificar-se
  **reduz** o poder: com teto agregado de 5%, o honesto identificado fica com 5,1%
  contra 11,2% se ficar privado. Quem coopera perde. Quem esconde ganha.

O custo de identificação (`c_id`) não muda nada: ele encarece as declarações do atacante,
mas a estratégia vencedora dele é **não declarar**, que custa zero.

### 7.2 Por que falha — e o motivo é o mesmo de antes

O teto agregado é um teto sobre o **stake declarado**. O teto por instância é um teto
sobre **cada instância**. Para um operador com 33% do stake:

- declarando um grupo: teto = 2–10% → poder de 2–10%;
- não declarando e fragmentando em 100 instâncias: teto de 1% × 33 instâncias cheias =
  **33%**.

Ou seja: **o regime privado é estritamente melhor que o identificado**, para qualquer
stake acima do teto agregado. A opção 5 não cria incentivo à identificação — cria
incentivo à fragmentação, exatamente o problema que existia.

Tentar corrigir puxando o teto por instância para baixo piora o outro lado: o operador
pequeno, que tem uma instância só, perde poder sem ter como fragmentar.

### 7.3 O problema anterior não era de calibração, e este também não é

A §3 já tinha apontado que o agrupamento não é verificável. A simulação mostra algo pior
e mais simples: **mesmo com agrupamento perfeitamente verificável e custo zero, o regime
não funciona.** A assimetria está no desenho, não na implementação.

> Qualquer regime que ofereça um teto *maior* para quem declara é melhor para quem
> declara — mas quem não declara sempre pode fragmentar até o teto por instância, e esse
> caminho não tem limite prático enquanto o teto por instância existir.

Para a identificação funcionar, o regime privado teria que ser **pior** que o
identificado. Mas torná-lo pior significa punir quem não se identifica — que é
precisamente a obrigação de identificação da Postura II, rejeitada.

### 7.4 Conclusão

**A opção 5 não resolve o problema.** Ela reproduz a contradição da Postura III por outro
caminho: existe uma estratégia privada (fragmentar e não declarar) que domina qualquer
estratégia identificada, e fechá-la exige tornar a privacidade custosa — o que é a
Postura II.

Isso é um resultado, não uma decisão. Nada foi adotado nem descartado formalmente. Mas a
evidência acumulada aponta para uma escolha que o projeto vinha evitando: **ou existe
alguma forma de teto agregado verificável sem identificação, ou o princípio de 16/12 não
é implementável sem identificação obrigatória.**

### 7.5 O que ainda não foi testado

- Teto agregado **maior** que o teto por instância × número de instâncias — a única
  configuração em que declarar poderia vencer. Exigiria teto agregado acima de 33%, o que
  não limita nada.
- Punição de instâncias não declaradas descobertas — mas não há como descobri-las, como
  a §3 mostrou.
- Um regime em que a fragmentação seja **detectável** por correlação de comportamento
  (voto coordenado, mesma infraestrutura). É detecção probabilística, não prova, e
  precisaria de modelagem própria. Não foi testado.
