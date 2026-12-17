# Registro de decisões e estado do projeto

Este documento separa decisões confirmadas de preferências, propostas e perguntas pendentes. A classificação deve ser atualizada somente após confirmação explícita do fundador.

## Direções aprovadas

| Tema | Estado | Registro |
|---|---|---|
| Ambição | Aprovada | Global |
| Filosofia econômica | Aprovada | Economia do protocolo é elemento central |
| Emissão | Aprovada como direção | Emissão decrescente; parâmetros pendentes |
| Distribuição | Aprovada como direção | Componente voltado ao desenvolvimento; percentuais e controles pendentes |
| Privacidade | Aprovada como direção | Opcional; implementação pendente |
| Arquitetura | Aprovada como direção | Híbrida; mecanismos ainda não escolhidos |
| Stablecoins | Aprovada como possibilidade | Integração opcional; NOVA continua sendo a moeda nativa principal |
| Abertura do projeto | Direção escolhida | Nascer público, com código e documentação abertos e participação comunitária desde o início |
| Fundação | Definida pelo fundador | Um único fundador inicial; isso não implica autoridade permanente de controle |
| Independência | Princípio conceitual escolhido | A rede deve poder continuar sem depender do fundador |
| Governança de desenvolvimento | Direção escolhida em 16/12/2026 | Modelo híbrido: mantenedores técnicos revisam qualidade e segurança; mudanças relevantes no protocolo passam por proposta e deliberação comunitária. Regras vinculantes, quóruns e mecanismos de adoção continuam pendentes. |
| Participação e validadores | Princípio aprovado em 16/12/2026 | A participação básica na rede deve ser ampla e não depender de riqueza. Atuar como validador exige critérios técnicos e econômicos proporcionais, sem permitir que patrimônio, isoladamente, determine poder ilimitado de consenso. Quantidades, requisitos, seleção e mecanismos anti-concentração continuam pendentes. |
| Modelo de validadores | Direção aprovada em 16/12/2026 | Modelo C (híbrido): combinar critérios econômicos com critérios técnicos/de desempenho para elegibilidade e participação dos validadores. O modelo não será puramente baseado em patrimônio nem dependerá exclusivamente de reputação subjetiva. Fórmula, pesos, seleção, limites, métricas, requisitos mínimos e consequências por falhas continuam pendentes; esta aprovação define a direção de desenho, não uma especificação pronta para implementação. |
| Postura sobre concentração e Sybil | **Aprovada em 17/12/2026; mecanismo reprovado em 17/12/2026** | **Postura III — consenso desenhado para que concentração não compense.** A NOVA não tentará limitar concentração por meio de identificação de operadores nem dependerá apenas de transparência e norma social. O consenso será desenhado para que acumular poder não gere ganho proporcional e para que a fragmentação de identidade tenha custo. **Justificativa:** é a única das três posturas analisadas que cumpre o princípio aprovado em 16/12 (patrimônio isolado não dá poder ilimitado de consenso) sem criar uma autoridade certificadora de operadores e sem conflitar com a privacidade opcional. **Alternativas consideradas e descartadas:** Postura I (transparência sem barreira, PoS linear) — contradiz o princípio de 16/12 e não oferece resposta codificada a um detentor de capital dominante; Postura II (identidade de operador, teto por operador) — cumpre o princípio no papel, mas cria o poder central que o projeto existe para evitar, exige identificação incompatível com participação ampla e privacidade opcional, e eleva o risco jurídico. Análise completa em [`DECISAO-CONCENTRACAO-VALIDADORES.md`](DECISAO-CONCENTRACAO-VALIDADORES.md). **Consequências e limites:** a postura é hipótese de trabalho condicionada à simulação; se for demonstrado que não existe calibração do custo de instância que impeça fragmentação sem excluir operadores pequenos, a decisão volta à mesa. **Condição de reversão acionada em 17/12/2026:** a simulação reprovou o mecanismo de teto por instância + custo por instância em todos os 64 cenários testados ([`SIMULADOR-CONCENTRACAO-RESULTADOS.md`](SIMULADOR-CONCENTRACAO-RESULTADOS.md)); a postura permanece como direção, mas **sem mecanismo aprovado**. **Ainda pendentes:** mecanismo de sorteio e sua verificabilidade; tamanho de comitê e frequência de rotação; regra de peso de voto dentro do comitê; fórmula e valor do custo de instância; teto de stake efetivo por validador; métricas de inclusão de operadores pequenos; análise formal de segurança e liveness. A Postura II permanece possível apenas como mecanismo opcional de certificação de operadores profissionais, nunca como base do consenso. |

## Decisões de licenciamento

| Tema | Estado | Registro |
|---|---|---|
| Código-fonte | Aprovada em 16/12/2026 | Apache License 2.0; arquivo `LICENSE` na raiz do repositório |
| Documentação | Aprovada em 16/12/2026 | Creative Commons Attribution 4.0 International (CC BY 4.0), separada da licença do código; arquivo `LICENSE-DOCS` na raiz. Escopo e regras para contribuições descritos no README e CONTRIBUTING. |

## Preferências e princípios em discussão — não são especificações finais

- Preferência pela opção adaptativa (D) para barreira de entrada de validadores.
- Prioridade de equilibrar descentralização, segurança e profissionalização.
- Recompensas proporcionais à contribuição útil, sem permitir que riqueza compre controle.
- Benefícios em dois programas separados: participação econômica e contribuição real.
- Benefícios econômicos adicionais sem poder ilimitado sobre consenso ou governança.
- Participantes podem apresentar sugestões e aconselhamento, sem autoridade para impor decisões.
- Referência ao modelo de fundador que inicia o projeto e depois deixa a rede independente.

## Propostas e candidatos não aprovados

- Cosmos SDK e CometBFT: candidatos de pesquisa, não stack escolhida.
- ML-DSA, SLH-DSA e ML-KEM: referências criptográficas para avaliação, não adoção aprovada.
- Staking misto, delegação não custodial, recompensas por emissão + taxas e slashing proporcional: propostas a estudar.
- Limites de influência, caps por operador e mecanismos anti-concentração: opções de pesquisa, sem mecanismo ou parâmetro aprovado. A direção geral foi decidida em 17/12/2026 (Postura III); fórmulas, tamanhos, custos e limites numéricos continuam sem aprovação.
- Certificação de identidade de operador (Postura II): descartada como base do consenso em 17/12/2026; permanece apenas como candidata a mecanismo opcional, caso a Postura III falhe na simulação.
- Mecanismo de teto de stake por instância + custo por instância (implementação testada da Postura III): **reprovado na simulação em 17/12/2026** (`docs/SIMULADOR-CONCENTRACAO-RESULTADOS.md`). Não é decisão de protocolo; é resultado que devolve a Postura III à mesa, conforme a condição registrada em 17/12/2026.
- Identificação opcional de operador com dois regimes de teto (opção 5): **reprovada na simulação em 17/12/2026** (`docs/OPCAO-5-IDENTIFICACAO-OPCIONAL.md` §7). Fragmentar sem declarar domina declarar em todos os cenários; torná-la desvantajosa exigiria punir quem não se identifica, que é a Postura II.

## Pendências principais

0. **Postura III — condição de reversão acionada em 17/12/2026.** A simulação não encontrou nenhuma calibração de teto e custo de instância que bloqueie a fragmentação sem excluir operadores pequenos; fragmentar compensa em todos os cenários testados. Em 17/12/2026 o fundador decidiu continuar pela **opção 5**: identificação de operador **opcional**, com teto agregado para quem se identifica e teto por instância para quem não se identifica. **A opção 5 também foi reprovada na simulação em 17/12/2026** ([`OPCAO-5-IDENTIFICACAO-OPCIONAL.md`](OPCAO-5-IDENTIFICACAO-OPCIONAL.md) §7): quem não declara e fragmenta mantém poder igual ao seu capital, enquanto quem declara fica limitado ao teto agregado — a privacidade domina a identificação em todos os cenários. Nenhum mecanismo está aprovado.
1. Desenho adaptativo da elegibilidade e seleção de validadores, incluindo requisitos técnicos e econômicos — agora sob a Postura III aprovada em 17/12/2026: definir sorteio verificável, tamanho de comitê, rotação, peso de voto, custo de instância e teto de stake efetivo.
2. Consenso híbrido concreto e finalidade.
3. Emissão, oferta inicial, cronograma e alocações.
4. Reserva de desenvolvimento e seus controles.
5. Staking, delegação, recompensas e penalidades.
6. Governança vinculante de mudanças, NIPs, quóruns e processo de emergência.
7. Privacidade opcional e modelo de ameaças.
8. Escalabilidade, desempenho e economia de taxas.
9. Stack de software e criptografia.
10. Stablecoins, pontes, custódia e riscos de contraparte.
11. Distribuição inicial, testnet, auditorias e lançamento.
12. Marca, estrutura e requisitos jurídicos.

## Regra de integridade

Nenhuma sugestão do assistente ou colaborador se torna decisão aprovada sem confirmação explícita do fundador. Toda decisão futura deve registrar data, justificativa, alternativas consideradas, consequências e itens ainda abertos.
