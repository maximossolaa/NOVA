# NOVA — Validator Research (v0.1)

**Status:** pesquisa inicial; não é especificação aprovada nem código de consenso.  
**Data:** 16/12/2026  
**Escopo:** comparar famílias de desenho para elegibilidade, seleção e participação de validadores.

## 1. Princípios de projeto já aprovados

1. Participação básica na rede deve ser ampla e não depender de riqueza.
2. Validar exige critérios técnicos e econômicos proporcionais.
3. Patrimônio, isoladamente, não pode conceder poder ilimitado de consenso.
4. Direção C aprovada: modelo híbrido, combinando critérios econômicos com critérios técnicos/de desempenho.
5. Preferência por uma barreira adaptativa, ainda sem mecanismo final aprovado.

Esta aprovação define uma direção de pesquisa. Não aprova valores mínimos, fórmulas de peso, quantidade de validadores, algoritmo de seleção, slashing ou implementação.

## 2. Distinções essenciais

- **Nó completo:** baixa/verifica e retransmite dados, valida regras e mantém estado. Não precisa necessariamente votar no consenso.
- **Validador:** participa das funções de consenso atribuídas pelo protocolo e pode ter poder de voto.
- **Operador:** pessoa/equipe/entidade que administra uma ou mais instâncias de validadores. Uma chave ou endereço não equivale necessariamente a um operador independente.
- **Stake/garantia econômica:** recurso bloqueado ou comprometido que pode criar custo para comportamento comprovadamente proibido. Não prova competência técnica.
- **Desempenho técnico:** disponibilidade, latência, participação correta, atualização de software e conformidade operacional. Não prova identidade única nem resistência Sybil.
- **Consenso:** conjunto completo de regras de resistência Sybil, seleção, proposta, votação, fork-choice/finalidade e incentivos. PoS isoladamente não é todo o consenso.

## 3. Quatro famílias comparadas

### A. Proof of Stake tradicional

**Ideia:** participantes comprometem moeda; a seleção e/ou peso de voto deriva do stake, com regras de recompensa e penalidade.

**Pontos fortes**
- Recurso escasso e verificável para elevar o custo de identidades Sybil.
- Incentivos e penalidades podem ser codificados e auditados.
- Modelo amplamente estudado e usado em redes públicas.

**Limitações**
- Pode concentrar influência em grandes detentores ou grandes operadores.
- Delegação pode ampliar acesso, mas também concentrar poder em poucos operadores populares.
- O capital comprometido não garante boa infraestrutura, diversidade geográfica ou operação competente.
- Regras de slashing precisam distinguir violações objetivamente prováveis de falhas de disponibilidade.

**Referência:** Ethereum usa stake, seleção pseudoaleatória ponderada por saldo efetivo, comitês, recompensas e penalidades. Seu desenho específico inclui depósito de 32 ETH por validador convencional; esse número não deve ser copiado como requisito da NOVA.

### B. Reputação técnica/desempenho como critério principal

**Ideia:** pontuar operadores com base em histórico verificável: disponibilidade, participação correta, qualidade operacional, resposta a incidentes e contribuições técnicas.

**Pontos fortes**
- Reconhece contribuição real e confiabilidade operacional.
- Pode reduzir a vantagem automática de quem possui mais capital.
- Permite incentivos por serviço útil, não apenas por manter moedas bloqueadas.

**Limitações críticas**
- Reputação não é, por si só, um recurso escasso resistente a Sybil: um agente pode criar muitas identidades e tentar construir histórico em cada uma.
- Histórico favorece incumbentes e pode dificultar entrada de novos operadores.
- Métricas podem ser manipuladas ou penalizar injustamente operadores afetados por falhas de internet, energia ou provedores.
- Uma autoridade que atribui reputação cria risco de centralização; pontuação inteiramente automática também pode ser explorada.

**Conclusão provisória:** desempenho deve ser métrica de elegibilidade, qualidade e recompensa, mas não deve ser tratado como substituto automático de resistência Sybil.

### C. BFT com conjunto de validadores selecionado economicamente

**Ideia:** um mecanismo de resistência Sybil (por exemplo, stake) define ou ajuda a definir um conjunto ativo; um protocolo BFT coordena proposta, votos e finalidade entre esse conjunto.

**Pontos fortes**
- Separa a pergunta “quem pode participar?” da pergunta “como o conjunto chega a acordo?”.
- Protocolos BFT podem oferecer finalidade determinística sob hipóteses explícitas de rede e limite de participantes bizantinos.
- Permite comitês menores que o conjunto total, dependendo do desenho.

**Limitações**
- BFT não resolve sozinho Sybil; precisa de admissão/seleção resistente a identidades falsas.
- Muitos protocolos BFT clássicos pressupõem comunicação e conjunto de participantes conhecidos no período de consenso; redes abertas precisam de mecanismo seguro para compor/rotacionar o conjunto.
- Comitês pequenos podem ficar vulneráveis a captura, aleatoriedade enviesada ou correlação de operadores.
- Limiares de segurança dependem do protocolo concreto. Não se deve copiar um “dois terços” sem definir pesos, quórum, rede e modelo de falhas.

**Referência:** CometBFT documenta um protocolo BFT usado no ecossistema Cosmos; a arquitetura exata e suas hipóteses precisam ser avaliadas antes de qualquer adoção.

### D. Modelo híbrido adaptativo (direção NOVA aprovada; mecanismo em aberto)

**Ideia de pesquisa:** combinar um critério econômico verificável para resistência Sybil/compromisso, critérios técnicos objetivos para elegibilidade e desempenho, e um mecanismo BFT para acordo/finalidade.

**Possíveis componentes a avaliar, sem aprovação individual:**
1. Requisitos mínimos técnicos públicos e testáveis.
2. Garantia econômica proporcional, com valor e função ainda a determinar.
3. Período de observação/probation para novos operadores, sem criar uma casta permanente de incumbentes.
4. Seleção pseudoaleatória auditável entre elegíveis.
5. Medição de desempenho com tolerância a falhas externas e regras de recurso/contestação.
6. Limites e alertas de concentração por operador, infraestrutura, jurisdição e provedor.
7. Delegação opcional e não custodial, se a análise demonstrar que amplia acesso sem concentrar excessivamente o poder.
8. Separação entre poder de consenso, remuneração por serviço e benefícios econômicos.

**Risco central:** um teto por chave/endereço pode ser contornado criando várias chaves. Pesos sublineares por identidade também podem ser explorados pela divisão de uma posição em várias identidades. Qualquer limite de concentração exige definir o que o protocolo consegue observar e quais custos/garantias tornam a divisão de identidades não vantajosa. Identificar operadores reais sem permissão pode exigir pressupostos de identidade que prejudicam privacidade e permissionlessness.

## 4. Comparação resumida

| Critério | A. PoS tradicional | B. Reputação técnica | C. BFT + seleção econômica | D. Híbrido adaptativo |
|---|---|---|---|---|
| Resistência Sybil | Econômica, conforme stake | Fraca se isolada | Depende do mecanismo de seleção | Precisa combinar recurso escasso e controles verificáveis |
| Reconhece desempenho | Possível, mas não central em todos os desenhos | Central | Pode ser incorporado na elegibilidade | Central, com métricas objetivas |
| Risco de concentração | Stake/delegação | Incumbência e autoridade de reputação | Seleção econômica e captura do comitê | Complexidade de equilibrar as dimensões |
| Complexidade | Média a alta | Alta em rede permissionless | Alta | Muito alta |
| Finalidade BFT | Não necessariamente | Não por si só | Sim, se protocolo e hipóteses forem definidos | Possível, ainda não especificada |
| Adequação à direção NOVA | Parcial | Insuficiente isoladamente | Componente promissor | Melhor alinhamento conceitual, ainda precisa ser provado |

## 5. Questões de segurança que não podemos ignorar

### 5.1 Limite bizantino e quóruns
Protocolos BFT clássicos frequentemente assumem que menos de um terço do poder relevante é bizantino, mas o limite exato e as condições dependem do protocolo. O desenho deve definir se o poder é contado por stake, por membro, por peso limitado ou por outra métrica. Um limite artificial de influência não pode quebrar a segurança matemática do quórum.

### 5.2 Ataque Sybil e concentração por operador
Milhares de endereços podem pertencer a uma única entidade. Métricas públicas devem distinguir, quando possível, distribuição por chave, operador, provedor, região e infraestrutura. A identificação perfeita de operadores não é realista numa rede pseudônima sem pressupostos adicionais.

### 5.3 Desempenho e justiça
Disponibilidade não deve ser medida por uma única janela curta. Falhas de rede, energia, software e provedores podem gerar falsos positivos. Penalidades severas devem se limitar a comportamentos objetivamente demonstráveis; indisponibilidade deve ter tratamento proporcional e cuidadosamente testado.

### 5.4 Entrada e saída
A rede precisa definir ativação, período de espera, rotação, retirada de garantia, período de risco residual e tratamento de validadores que ficam offline. Nada disso está definido ainda.

### 5.5 Independência do fundador
Nenhum critério de elegibilidade, reputação, lista de validadores ou chave de emergência deve depender permanentemente de aprovação pessoal do fundador. Procedimentos de atualização e recuperação devem ser públicos, auditáveis e governados por regras do protocolo.

## 6. Hipótese de arquitetura a testar — não aprovada

Uma hipótese de pesquisa coerente com a direção C seria:

1. Qualquer pessoa pode operar um nó completo e verificar a rede.
2. Candidatos a validador demonstram requisitos mínimos técnicos e comprometem uma garantia econômica.
3. O protocolo mede desempenho por evidências objetivas e janelas de tempo suficientemente robustas.
4. Um mecanismo público de seleção escolhe validadores/comitês de forma imprevisível e verificável.
5. Um protocolo BFT definido posteriormente organiza votos e finalidade.
6. Recompensas distinguem participação correta, disponibilidade e contribuições úteis; penalidades são proporcionais e baseadas em evidências.
7. Painéis públicos monitoram concentração, disponibilidade e diversidade, sem fingir que endereço equivale a operador.

Cada passo precisa ser submetido a análise formal, simulação adversarial e revisão externa. Esta hipótese não deve ser implementada como consenso de produção.

## 7. Plano de investigação e testes

1. Escolher protocolos concretos para comparação: Ethereum/Gasper, CometBFT e ao menos uma alternativa BFT/PoS.
2. Mapear para cada um: modelo de rede, adversário, Sybil resistance, quórum, finalidade, seleção, aleatoriedade, slashing e recuperação.
3. Criar simulador com cenários de distribuição de stake, operadores multi-identidade, falhas correlacionadas e ataques.
4. Testar métricas técnicas: uptime, latência, participação correta e comportamento em falhas.
5. Avaliar riscos de delegação, concentração e barreiras de entrada.
6. Só então propor uma especificação NOVA versionada e submetê-la à revisão comunitária.

## 8. Fontes iniciais

- Ethereum — visão geral de mecanismos de consenso: https://ethereum.org/developers/docs/consensus-mechanisms/
- Ethereum — Proof of Stake: https://ethereum.org/developers/docs/consensus-mechanisms/pos/
- Ethereum — recompensas e penalidades: https://ethereum.org/developers/docs/consensus-mechanisms/pos/rewards-and-penalties/
- Ethereum — ataques e defesas: https://ethereum.org/developers/docs/consensus-mechanisms/pos/attack-and-defense/
- Ethereum Consensus Specifications: https://github.com/ethereum/consensus-specs
- Cosmos Gaia — FAQ de validadores: https://github.com/cosmos/gaia/blob/main/docs/docs/validators/validator-faq.md
- Platt & McBurney (2023), revisão sobre resistência Sybil: https://doi.org/10.3390/algorithms16010034
- Biryukov & Feher (2020), ReCon: Sybil-resistant consensus from reputation: https://doi.org/10.1016/j.pmcj.2019.101109
- NIST IR 8460 — State Machine Replication and Consensus with Byzantine Adversaries: https://csrc.nist.gov/pubs/ir/8460/ipd

## 9. Conclusão provisória

A pesquisa inicial indica que reputação/desempenho, isoladamente, não resolve o problema de identidades Sybil em uma rede pública permissionless. PoS oferece um mecanismo econômico de resistência Sybil, mas pode concentrar influência. BFT pode organizar o acordo e a finalidade, mas precisa de um conjunto de participantes selecionado com segurança.

Portanto, o caminho mais coerente para investigar a NOVA é um desenho híbrido no qual:
- o componente econômico ajude a resistir a Sybil e crie compromisso;
- o componente técnico meça competência e serviço;
- o componente BFT organize o consenso e a finalidade;
- mecanismos de diversidade e concentração sejam avaliados sem presumir que um simples teto por endereço resolve o problema.

**Nenhuma fórmula, requisito, parâmetro ou tecnologia foi aprovada neste documento.**
