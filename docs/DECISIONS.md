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
- Limites de influência, caps por operador e mecanismos anti-concentração: opções de pesquisa, sem mecanismo ou parâmetro aprovado.

## Pendências principais

1. Desenho adaptativo da elegibilidade e seleção de validadores, incluindo requisitos técnicos e econômicos.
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
