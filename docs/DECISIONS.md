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
| Postura sobre concentração e Sybil | **Superada em 17/12/2026 pela decisão de consenso** | **Postura III — abandonada em 17/12/2026.** A Postura III (consenso desenhado para que concentração não compense) foi aprovada em 17/12/2026 e teve o seu mecanismo reprovado na simulação no mesmo dia ([`SIMULADOR-CONCENTRACAO-RESULTADOS.md`](SIMULADOR-CONCENTRACAO-RESULTADOS.md)), e a alternativa da opção 5 também ([`OPCAO-5-IDENTIFICACAO-OPCIONAL.md`](OPCAO-5-IDENTIFICACAO-OPCIONAL.md) §7). Em 17/12/2026 o fundador decidiu **abandonar a Postura III** e adotar o consenso descrito na linha abaixo. Esta linha fica como registro histórico da direção abandonada. **Postura II** (identidade de operador) continua descartada como base do consenso e permanece possível apenas como mecanismo opcional de certificação de operadores profissionais. **Postura I** não foi readotada formalmente; o consenso escolhido tem peso linear ao stake, que era o que a Postura I propunha, mas com finalidade explícita e slashing, que a Postura I não tinha. |
| Consenso | **Aprovada em 17/12/2026** | **Base Gasper (Ethereum) com elegibilidade pelo Modelo C.** Sorteio de validador ponderado pelo stake; peso de voto **estritamente linear** ao stake, sem teto por operador; escolha de cadeia por LMD-GHOST; finalidade por Casper FFG com 2/3 do stake; slashing como consequência de falha comprovada. A elegibilidade combina depósito econômico e desempenho medido, conforme o Modelo C aprovado em 16/12. **A NOVA não tem teto de poder por operador.** **Justificativa:** as três redes em produção (Bitcoin, Ethereum, Solana) funcionam sem teto por operador, e as duas tentativas da NOVA de criar um teto falharam na simulação; copiar um desenho testado em produção é preferível a um diferencial que impede o consenso de existir. Análise em [`REAPROVEITAR-CONSENSO-EXISTENTE.md`](REAPROVEITAR-CONSENSO-EXISTENTE.md). **Consequência explícita:** o princípio aprovado em 16/12 ("patrimônio isoladamente não determina poder ilimitado de consenso") deixa de ser cumprido por mecanismo de consenso e passa a ser cumprido apenas por consequência econômica (ter stake rende proporcionalmente; atacar custa o stake). Isso foi aceito conscientemente pelo fundador. **Ainda pendentes:** mecanismo de sorteio verificável (RANDAO ou alternativa); valor do depósito mínimo; parâmetros de slashing; tamanho de conjunto de validadores e custo de sincronização de LMD-GHOST; métricas de desempenho do Modelo C e limiar de inelegibilidade; análise formal de segurança e liveness. |
| Diferencial do projeto | **Direção aprovada em 17/12/2026** | **Sobrevivência criptográfica + conformidade verificável.** A NOVA existe para quem vai precisar prestar contas daqui a 10, 30 ou 100 anos e não quer que o registro financeiro se perca no caminho: endereço e saldo que não quebram quando o esquema de assinatura muda, e registro que terceiros podem auditar sem confiar em custodiante. **Justificativa:** é o único diferencial que a rede controla (isenção fiscal depende do Estado do usuário, não da rede), que fica mais valioso com o tempo (a migração pós-quântica se aproxima e ninguém migrou) e que responde a "por que não usar o Ethereum" (o endereço do Ethereum deriva de chave ECDSA e não migra sem dor; a NOVA nasceu com endereço de tamanho fixo). Análise em [`DIFERENCIAL.md`](DIFERENCIAL.md) e [`DIFERENCIAL-ESCOLHIDO.md`](DIFERENCIAL-ESCOLHIDO.md). **Não é diferencial:** isenção fiscal (avaliada e recusada), velocidade, privacidade por padrão. **Ainda pendentes:** formulação aprovada; se a conformidade fica fora do protocolo como recomendado; qual peça vem primeiro (migração de algoritmo ou recibo verificável); aceitação de público técnico e crescimento lento. |

## Decisões de licenciamento

| Tema | Estado | Registro |
|---|---|---|
| Código-fonte | Aprovada em 16/12/2026 | Apache License 2.0; arquivo `LICENSE` na raiz do repositório |
| Documentação | Aprovada em 16/12/2026 | Creative Commons Attribution 4.0 International (CC BY 4.0), separada da licença do código; arquivo `LICENSE-DOCS` na raiz. Escopo e regras para contribuições descritos no README e CONTRIBUTING. |

## Decisões de implementação do núcleo

Estas não são escolhas de direção do projeto: são decisões técnicas tomadas dentro de uma direção já aprovada, registradas porque mudam o que o código aceita como válido.

| Tema | Estado | Registro |
|---|---|---|
| Transação assinada dentro do bloco | **Implementada em 18/12/2026** (commit `36eef3b`) | `Block.transactions` é `Vec<SignedTransaction>`, não `Vec<Transaction>`. **Por quê:** a revisão profunda de 17/12 ([`REVISAO-PROFUNDA-2026-12-17b.md`](REVISAO-PROFUNDA-2026-12-17b.md) §2) mostrou uma sonda movendo saldo de uma conta sem a assinatura do dono; a única proteção era a honestidade do produtor. **Consequência:** o bloco só é bem formado se cada transferência estiver assinada pela conta que ela debita. **Custo:** muda o formato de wire (vetor CBOR regenerado) e invalida cadeias gravadas por versões anteriores. Feito agora porque não existe rede ainda. |
| A folha de Merkle compromete-se à assinatura | **Implementada em 18/12/2026** | A pré-imagem da folha inclui `public_key` e `signature`, além da transferência. **Por quê:** uma raiz sobre transferências nuas permitiria ao produtor trocar uma assinatura por outra mantendo a mesma raiz. **Consequência:** trocar a assinatura muda a raiz e quebra o compromisso do header. |
| Gênese é alocação, não transferência | **Implementada em 18/12/2026** | O corpo de um bloco de altura 0 sem pai é a alocação inicial. Ele tem domínio de assinatura próprio (`NOVA-GENESIS-ALLOCATION`) e funções próprias (`sign_allocation` / `verify_allocation`). **Por quê:** a regra "remetente ≠ destinatário" recusaria a própria alocação que cria a cadeia, porque uma gênese não tem estado anterior de onde debitar. **Consequência:** o decoder lê a forma sem aplicar a regra de transferência; quem decide se uma entrada é transferência ou alocação é o bloco que a carrega. |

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
- Limites de influência e caps por operador: **deixaram de ser objetivo do consenso em 17/12/2026**. O consenso aprovado (Gasper) tem peso estritamente linear ao stake, sem teto por operador. Qualquer limite de poder passa a depender de consequência econômica (slashing), não de mecanismo de consenso.
- Certificação de identidade de operador (Postura II): descartada como base do consenso em 17/12/2026; permanece apenas como candidata a mecanismo opcional de certificação de operadores profissionais.
- Mecanismo de teto de stake por instância + custo por instância (implementação testada da Postura III): **reprovado na simulação em 17/12/2026** (`docs/SIMULADOR-CONCENTRACAO-RESULTADOS.md`). Com o abandono da Postura III, o mecanismo deixa de ter objetivo — fica como resultado negativo registrado, para que ninguém o reproponha sem saber que já foi testado.
- Identificação opcional de operador com dois regimes de teto (opção 5): **reprovada na simulação em 17/12/2026** (`docs/OPCAO-5-IDENTIFICACAO-OPCIONAL.md` §7). Fragmentar sem declarar domina declarar em todos os cenários; torná-la desvantajosa exigiria punir quem não se identifica, que é a Postura II.

## Decisões econômicas e de consenso aprovadas em 18/12/2026

O fundador aceitou todas as recomendações de
[`DECISOES-PENDENTES-ENQUETE.md`](DECISOES-PENDENTES-ENQUETE.md). O registro
completo, com o raciocínio de cada escolha e as consequências no código, está em
[`PARAMETROS-ECONOMICOS-2026-12-18.md`](PARAMETROS-ECONOMICOS-2026-12-18.md).

- **Suprimento**: teto fixo de **100.000.000 NOVA**, no protocolo. A gênese nasce
  **vazia**: a moeda nasce só da emissão, não de uma alocação inicial. Uma moeda
  que nasce com 100% num endereço é uma moeda com dono, e o diferencial da NOVA é
  não depender de confiança.
- **Emissão**: **halving a cada 4 anos**, **100% para os validadores**, sem
  reserva de desenvolvimento nesta etapa.
- **Depósito mínimo de validador**: **proporcional ao suprimento**, não fixo.
  Depósito fixo envelhece; proporcional mantém a pergunta certa.
- **Conjunto de validadores**: **128**, como parâmetro de rede e não constante —
  é o único tamanho testável numa testnet.
- **Slashing**: **só double-vote e surround-vote**, valor fixo. **Inatividade não
  é punida**: pune quem tem internet ruim e premia datacenter.
- **Sorteio**: **RANDAO**, sem VDF. O ataque do último revelador é um risco
  conhecido de uma rodada; um VDF é complexidade não auditada.
- **Épocas**: 32 slots por época, justificação em 2, finalidade em 4 — os números
  do Ethereum, a mudar só depois de medir.
- **Modelo C**: métrica é **só uptime de votos** (95% na janela, expulsão após
  duas janelas seguidas). É a única métrica que a rede mede e qualquer nó
  verifica sem confiar em oráculo.
- **Governança**: **NIP + revisão de mantenedores + quórum de validadores**.
- **Taxa**: **proporcional ao tamanho da transação**, com piso, paga ao
  **produtor do bloco**. **Sem queima**: queimar torna o teto fixo uma meta
  móvel.
- **Pagamento**: **endereço único**, sem identificador de fatura no protocolo.
  Fatura pertence à camada de aplicação.

Estas decisões **substituem** as pendências 1 a 5 da lista abaixo no que diz
respeito aos parâmetros; o mecanismo do Gasper continua por escrever.

## Pendências principais

0. **Postura III — encerrada em 17/12/2026.** A condição de reversão foi acionada no mesmo dia em que a postura foi aprovada, e o fundador decidiu abandoná-la em favor do consenso Gasper (ver linha "Consenso"). O registro abaixo fica como histórico. A simulação não encontrou nenhuma calibração de teto e custo de instância que bloqueie a fragmentação sem excluir operadores pequenos; fragmentar compensa em todos os cenários testados. Em 17/12/2026 o fundador decidiu continuar pela **opção 5**: identificação de operador **opcional**, com teto agregado para quem se identifica e teto por instância para quem não se identifica. **A opção 5 também foi reprovada na simulação em 17/12/2026** ([`OPCAO-5-IDENTIFICACAO-OPCIONAL.md`](OPCAO-5-IDENTIFICACAO-OPCIONAL.md) §7): quem não declara e fragmenta mantém poder igual ao seu capital, enquanto quem declara fica limitado ao teto agregado — a privacidade domina a identificação em todos os cenários. Com o abandono da Postura III em 17/12/2026, a linha de pesquisa de mecanismos anti-concentração está **encerrada**; o consenso aprovado não tem teto por operador.
1. Parâmetros do consenso Gasper aprovado em 17/12/2026: mecanismo de sorteio verificável, valor do depósito mínimo, parâmetros de slashing, tamanho do conjunto de validadores e custo de sincronização de LMD-GHOST.
2. Elegibilidade pelo Modelo C: quais métricas de desempenho, medidos como, e qual limiar torna um operador inelegível.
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
