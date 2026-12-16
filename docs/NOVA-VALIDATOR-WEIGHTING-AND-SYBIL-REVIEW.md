# NOVA — Revisão de pesos não lineares e risco Sybil

**Status:** documento de pesquisa; não constitui decisão de protocolo.  
**Data:** 16/12/2026

## 1. Objetivo

Examinar se pesos de consenso sublineares — como raiz quadrada ou logaritmo do stake — poderiam reduzir a concentração de poder entre validadores e, ao mesmo tempo, evitar que um mesmo operador aumente sua influência simplesmente dividindo seu stake entre várias identidades.

A direção híbrida de validadores (critérios econômicos + técnicos/de desempenho) continua sendo a direção de pesquisa aprovada para NOVA. Nenhuma fórmula de peso foi aprovada.

## 2. O que a literatura sugere

Motepalli e Jacobsen estudam métricas de descentralização em dez redes PoS e propõem dois modelos de peso:
- **SRSW:** peso proporcional à raiz quadrada do stake, (w(s)=\sqrt{s}).
- **LSW:** peso logarítmico, (w(s)=\ln(1+s)).

O trabalho relata melhora em métricas como Gini, HHI e coeficientes de Nakamoto quando esses pesos são aplicados aos conjuntos de validadores analisados. Isso é evidência de que pesos sublineares podem achatar a distribuição de influência observada; não demonstra, por si só, que o sistema seja resistente a Sybil ou que seja seguro sob todas as estratégias adversariais.

Referências:
- Motepalli & Jacobsen, *Decentralization in PoS Blockchain Consensus: Quantification and Advancement* (2025): https://msrg.github.io/publications/decentralization-in-pos-blockchain-consensus-quantification-and-advancement/
- Preprint: https://arxiv.org/abs/2504.14351

## 3. O problema matemático da divisão de identidades

Se o peso é calculado separadamente por chave/identidade, uma função côncava não garante resistência à divisão.

Para stake total (S) dividido igualmente entre (n) identidades:

- Peso sem divisão com raiz: \(\sqrt{S}\).
- Peso agregado após divisão: \(n\sqrt{S/n}=\sqrt{nS}\).

Logo, para (n>1), o peso agregado cresce. O mesmo tipo de problema pode ocorrer com funções logarítmicas: em geral, (n\ln(1+S/n)) pode superar \(\ln(1+S)\).

**Implicação:** não podemos escolher raiz quadrada ou logaritmo e presumir que o problema Sybil foi resolvido. O resultado depende de como o protocolo agrega identidades, calcula recompensas, cobra custos e seleciona validadores.

## 4. Custos e limites das possíveis defesas

Famílias de mecanismos a estudar, sem escolher uma neste momento:

1. **Custo mínimo por identidade:** pode dificultar a fragmentação, mas um mínimo alto também exclui operadores pequenos.
2. **Custo operacional/recursos por participação:** pode ligar prioridade ou capacidade a recursos verificáveis; é necessário definir o que é medido e como evitar barreiras injustas.
3. **Agregação por operador:** tecnicamente desejável para medir concentração real, mas identificar um operador único em uma rede permissionless é difícil sem introduzir pressupostos de identidade.
4. **Delegação:** pode ampliar o acesso ao stake, mas também concentrar poder em operadores populares ou grandes pools.
5. **Seleção de comitês:** pode limitar o conjunto ativo por época, mas exige aleatoriedade verificável, análise de segurança e proteção contra manipulação da seleção.

A documentação de Ethereum distingue resistência Sybil de consenso/fork choice: PoS fornece um custo econômico para múltiplas identidades, mas não substitui o protocolo de consenso. A documentação de Solana descreve stake-weighted QoS como um mecanismo adicional para priorização de tráfego, não como solução geral para concentração de consenso.

Referências:
- Ethereum, *Consensus mechanisms*: https://ethereum.org/developers/docs/consensus-mechanisms/
- Solana, *Stake-weighted Quality of Service*: https://solana.com/developers/docs/defi/stake-weighted-qos
- Platt & McBurney, revisão sobre resistência Sybil em mecanismos de consenso: https://www.mdpi.com/1999-4893/16/1/34

## 5. Cuidado com conclusões excessivas

Melhorar Gini, HHI ou Nakamoto calculados por chave não significa necessariamente melhorar a descentralização entre operadores independentes. Cem chaves podem pertencer à mesma organização, infraestrutura, jurisdição ou grupo coordenado.

Por isso, futuras simulações devem separar pelo menos:
- distribuição de stake por chave;
- distribuição de peso de consenso por chave;
- distribuição agregada por operador (quando conhecida no cenário simulado);
- concentração operacional (provedor, região, cliente de software), como dimensão separada.

Uma crítica técnica independente publicada sobre o artigo de 2025 também questiona a derivação de algumas condições de custo contra fragmentação. Essa crítica não deve ser tratada como veredito definitivo: a derivação precisa ser reproduzida e conferida diretamente antes de qualquer uso em NOVA. A conclusão segura, por ora, é que as fórmulas de custo e as hipóteses econômicas exigem auditoria matemática independente.

## 6. Plano de testes para o simulador NOVA

Quando o simulador for implementado, comparar pelo menos:

### Distribuições
- stake relativamente uniforme;
- distribuição moderadamente concentrada;
- um operador dominante e uma cauda de operadores pequenos;
- delegação concentrada em poucos operadores.

### Estratégias de identidade
- 1, 2, 5, 10, 25, 50 e 100 chaves controladas pelo mesmo operador;
- divisão igual e desigual do stake;
- múltiplos operadores independentes versus identidades sob controle comum.

### Regras de peso
- linear: (w(s)=s);
- raiz: (w(s)=\sqrt{s});
- log: (w(s)=\ln(1+s));
- variantes com custo mínimo ou agregação, apenas como cenários experimentais.

### Métricas
- HHI;
- Gini;
- coeficiente de Nakamoto para limiares explicitamente definidos;
- poder agregado do mesmo operador após divisão de chaves;
- participação mínima necessária para atingir limiares de segurança e de disponibilidade.

### Cenários operacionais futuros
- validadores offline;
- falhas correlacionadas por provedor/região/cliente;
- seleção aleatória de comitês;
- probabilidade de um comitê exceder o limiar bizantino assumido.

Todos os resultados devem declarar hipóteses, sementes aleatórias e limitações. Simulação não substitui prova formal, auditoria de implementação ou análise de segurança.

## 7. Conclusão provisória para NOVA

1. Pesos sublineares merecem entrar no laboratório de simulação.
2. Não devem ser adotados antes de testar explicitamente divisão de identidades.
3. A unidade relevante para descentralização é o controle independente, não apenas a chave pública.
4. O protocolo não deve presumir que consegue identificar operadores únicos sem explicar os pressupostos e os custos de privacidade.
5. Nenhuma fórmula, custo mínimo, limite de stake ou tamanho de comitê foi aprovado.

**Próxima etapa:** construir um simulador reprodutível para comparar os cenários acima e documentar os resultados antes de propor parâmetros.
