# NOVA — Pesquisa de concentração e resistência Sybil (v0.2)

**Status:** análise exploratória; não é especificação aprovada.  
**Data:** 16/12/2026  
**Relacionamento:** complemento de `NOVA-VALIDATOR-RESEARCH.md`.

## 1. Pergunta central

Como reduzir a concentração do poder de consenso sem abrir uma brecha para que um único participante divida seu capital ou infraestrutura em milhares de identidades?

A pesquisa acadêmica confirma que, em redes permissionless, contar endereços ou chaves não equivale a contar pessoas/operadores. Sem uma autoridade de identidade confiável, a defesa Sybil normalmente depende de algum recurso escasso ou verificável. Uma revisão sistemática de Platt e McBurney (2023), que analisou 483 trabalhos selecionados de um conjunto de 21.799 registros, conclui que mecanismos fortes em ambientes permissionless se concentram principalmente em recursos como Proof of Work e Proof of Stake; reputação isolada tende a oferecer proteção mais limitada.

## 2. Descoberta crítica: peso sublinear pode incentivar divisão de identidades

Um estudo de 2025 de Motepalli e Jacobsen avalia métricas de descentralização e propõe modelos de peso por raiz quadrada (SRSW) e logaritmo (LSW), relatando melhora em métricas de concentração em suas avaliações.

Isso é uma linha de pesquisa relevante, mas não podemos importar a fórmula sem analisar a unidade sobre a qual ela é aplicada.

Se o protocolo aplicar uma função côncava separadamente a cada chave/validador, dividir uma posição em várias chaves pode aumentar o peso agregado.

Exemplo ilustrativo com stake total 100:
- Uma identidade com peso raiz quadrada: √100 = 10.
- Dez identidades com stake 10 cada: 10 × √10 ≈ 31,62.

Portanto, peso raiz quadrada por chave, sem proteção contra divisão de identidades, pode premiar a fragmentação. Uma função logarítmica aplicada por chave pode apresentar problema semelhante.

**Implicação para a NOVA:** não basta escolher uma fórmula que reduza a influência de grandes saldos. Precisamos definir a unidade de agregação (chave, validador, operador, entidade ou outro conceito) e testar o incentivo à fragmentação. Em uma rede pseudônima, identificar operadores comuns sem criar uma autoridade central é difícil. Não há solução mágica ou gratuita.

## 3. Métricas para medir concentração

Nenhuma métrica isolada representa descentralização completa.

### 3.1 Nakamoto coefficient
Menor número de participantes/operadores que, somados, alcançam o limiar necessário para comprometer uma propriedade definida da rede. É essencial especificar qual limiar: por exemplo, bloquear finalidade ou ultrapassar o limite de segurança do protocolo.

### 3.2 Gini
Mede desigualdade na distribuição de stake, poder de voto, recompensas ou outra variável. Um Gini baixo em stake não garante diversidade de operadores, provedores, jurisdições ou software.

### 3.3 HHI
Soma dos quadrados das participações de cada unidade analisada. Deve ser calculado separadamente para stake, poder de voto, operadores conhecidos, provedores e regiões, quando os dados existirem.

### 3.4 Diversidade operacional
Distribuição por:
- operador independente, quando identificável;
- provedor de nuvem/datacenter;
- sistema autônomo/rede e conectividade;
- jurisdição;
- cliente de software;
- localização geográfica;
- dependências compartilhadas.

Os dados podem ser incompletos ou falsificados. A NOVA deve publicar limitações de medição, não apresentar estimativas como verdade absoluta.

## 4. Ameaças e respostas possíveis a investigar

| Ameaça | Por que importa | Linhas de defesa a testar | Limitação |
|---|---|---|---|
| Dividir stake em muitas chaves | Contorna teto por chave e pode explorar pesos sublineares | Seleção ponderada por stake agregado; custos por instância; desenho de comitê; limites por unidade verificável | Agregação real de operadores é difícil sem identidade |
| Delegar a poucos operadores | Participação ampla pode coexistir com consenso concentrado | Transparência de delegação; limites de concentração; incentivos a operadores menores | Delegadores podem contornar limites por múltiplas contas |
| Operadores sob mesmo provedor | Falha comum pode derrubar vários validadores | Métricas de diversidade de infraestrutura; alertas; incentivos de diversidade | Localização/provedor pode ser ocultado ou mudar |
| Captura econômica | Atacante acumula stake ou compra delegações | Monitoramento de concentração; custo de ataque; regras de saída e slashing | Preço de mercado não é garantia de segurança |
| Reputação manipulada | Histórico artificial ou conluio | Métricas objetivas e auditáveis; período de observação; evidência verificável | Novos participantes podem sofrer desvantagem |
| Penalidade por falha externa | Internet/energia/provedor falha sem má-fé | Janelas de avaliação; penalidades graduais; separar falha de disponibilidade de fraude | Tolerância excessiva pode reduzir liveness |

## 5. Três famílias de peso a simular

Estas são experiências de laboratório, não recomendações nem decisões.

### Modelo 1 — Peso linear
\[
w_i = s_i
\]
O peso cresce na mesma proporção do stake. É simples e alinhado ao recurso econômico, mas tende a refletir concentração de capital diretamente.

### Modelo 2 — Peso côncavo por chave
\[
w_i = \sqrt{s_i} \quad \text{ou} \quad w_i = \log(1+s_i)
\]
Pode reduzir a concentração medida por chave, mas pode incentivar fragmentação em várias chaves. Não usar sem teste explícito de Sybil splitting.

### Modelo 3 — Seleção econômica + comitê aleatório
Stake define elegibilidade/probabilidade de seleção; um conjunto limitado participa de uma rodada BFT. A segurança depende da aleatoriedade, do tamanho do comitê, da distribuição de stake e dos limiares do protocolo. Comitês pequenos podem ser capturados; aleatoriedade enviesável é risco crítico.

## 6. Cenários mínimos de simulação

O simulador deverá permitir alterar:
- número de validadores e operadores;
- distribuição inicial de stake (uniforme, Zipf, Pareto e casos extremos);
- fração do stake controlada pelo atacante;
- número de chaves por operador;
- divisão de stake entre chaves;
- delegação para operadores;
- taxa de falhas offline e falhas correlacionadas;
- tamanho e frequência de rotação de comitês;
- função de peso e regra de seleção.

Métricas de saída:
- participação de voto por operador e por chave;
- Nakamoto coefficient para limiares configuráveis;
- Gini e HHI de stake e poder de voto;
- probabilidade estimada de um comitê exceder o limite bizantino, sob hipóteses explícitas;
- probabilidade de indisponibilidade/quebra de liveness;
- vantagem obtida por dividir uma posição em N chaves;
- concentração por provedor e região, em cenários com dados conhecidos.

O simulador não provará segurança. Servirá para encontrar cenários ruins e orientar análise formal.

## 7. Hipóteses que merecem teste primeiro

1. Peso de voto linear por stake é simples, mas pode gerar concentração excessiva.
2. Peso sublinear por chave pode ser vulnerável à fragmentação de identidade.
3. Reputação técnica pode melhorar qualidade operacional, mas não deve ser considerada resistência Sybil independente.
4. Comitês BFT podem reduzir custo de comunicação, mas exigem seleção imprevisível, distribuição segura e tamanho adequado.
5. A diversidade de operadores e infraestrutura precisa ser medida separadamente da distribuição de stake.

## 8. Fontes e leituras

- Platt, M.; McBurney, P. (2023), *Sybil in the Haystack: A Comprehensive Review of Blockchain Consensus Mechanisms in Search of Strong Sybil Attack Resistance*, Algorithms 16(1), 34. https://doi.org/10.3390/algorithms16010034
- Motepalli, S.; Jacobsen, H.-A. (2025), *Decentralization in PoS Blockchain Consensus: Quantification and Advancement*, IEEE Transactions on Network and Service Management. Página dos autores: https://msrg.github.io/publications/decentralization-in-pos-blockchain-consensus-quantification-and-advancement/
- NIST IR 8460, *State Machine Replication and Consensus with Byzantine Adversaries*: https://csrc.nist.gov/pubs/ir/8460/ipd
- Ethereum, *Consensus mechanisms*: https://ethereum.org/developers/docs/consensus-mechanisms/
- Ethereum Consensus Specifications: https://github.com/ethereum/consensus-specs

## 9. Conclusão provisória

A direção mais promissora para investigar continua sendo híbrida: recurso econômico verificável para limitar identidades Sybil, métricas técnicas para avaliar serviço, e protocolo BFT para acordo/finalidade.

Mas o conflito entre descentralização e resistência Sybil permanece. Um teto por chave é contornável; reputação isolada não resolve identidades falsas; pesos sublineares podem criar incentivo à divisão. O protocolo precisa ser avaliado por poder agregado controlável, não apenas por número de endereços.

**Nenhum mecanismo ou parâmetro está aprovado por este documento.**
