# NOVA — Revisão técnica do estado atual e próximos passos

**Data:** 17/12/2026
**Autor:** revisão assistida (AbacusAI Bot), a partir do código, dos documentos e do Dossiê Mestre de 16/12/2026.
**Status:** análise técnica. **Nenhuma decisão aprovada por este documento.** Cada item abaixo é uma observação, uma pergunta ou uma proposta; nada aqui substitui a confirmação explícita do fundador registrada em `docs/DECISIONS.md`.

---

## 1. O que foi verificado nesta revisão (fatos, não estimativas)

Executado na máquina do fundador, em `C:/Users/drgus/Projects/NOVA`, branch `prototype/rust-core`:

| Verificação | Comando | Resultado |
|---|---|---|
| Formatação | `cargo fmt --all -- --check` | Sem diferenças |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | Sem avisos |
| Testes | `cargo test --workspace` | **202 testes, 202 aprovados, 0 falhas** (169 unitários + 33 de integração) |

Composição do repositório: 1 crate (`nova-core`, ~5.800 linhas entre `src/` e `tests/`), 13 documentos em `docs/`, licença Apache-2.0 (código) e CC BY 4.0 (documentação), DCO adotado, CI com fmt + clippy + testes.

**O que o código realmente faz hoje:** estruturas de transação e bloco, serialização CBOR determinística com limites de recurso, decodificação estrita, separação de domínio para hash, SHA-256/BLAKE3, identidade Ed25519, endereço experimental `nova:...`, transação assinada com `network_id` de 32 bytes.

**O que o código não faz:** saldos, estado, execução, taxas, consenso, rede P2P, armazenamento, seleção de validadores, emissão. A referência de bloco pai ainda é uma string opaca, não um hash verificado. Isso está corretamente declarado nos documentos.

---

## 2. Pontos fortes reais (não elogio, evidência)

1. **Disciplina de registro.** `DECISIONS.md` separa aprovado / preferência / pendência, e o Dossiê Mestre repete a regra de integridade. Isso é raro em projetos de moeda e é o ativo mais valioso que você tem hoje.
2. **Rigor incomum no núcleo.** Limites de recurso explícitos, rejeição de codificações não determinísticas, testes adversariais e de propriedade (`proptest`), vetores fixos de conformidade, separação de domínio no hash, `verify_strict` no Ed25519, zeroização de material secreto. Para um protótipo de terceira semana, está acima da média.
3. **Honestidade nos documentos de pesquisa.** Os textos sobre validadores e Sybil chegam à conclusão correta de que peso sublinear por chave premia fragmentação, e não vendem a fórmula como solução.
4. **Escolha de Rust.** Boa para um núcleo de consenso: sem coletor de lixo, verificação de memória, ferramental de teste maduro.

---

## 3. Riscos e lacunas — em ordem de urgência

### 3.1 Trabalho não versionado (urgente, mecânico)

Na data desta revisão, `git status` mostra 6 arquivos modificados e 5 caminhos novos **sem commit** — incluindo módulos inteiros (`decoding.rs`, `identity.rs`, `signed_transaction.rs`, `signed_transaction_codec.rs`) e a pasta `tests/`. Todo o trabalho de assinatura, endereço e decodificação estrita existe apenas no disco local.

- **Risco:** perda do trabalho; CI não valida o que não foi enviado; nenhum histórico para revisão independente.
- **Ação:** commitar em unidades pequenas e temáticas (ex.: "decoding estrito + limites", "identidade Ed25519", "transação assinada + codec", "CI: fmt/clippy"), com `-s` para o DCO, e abrir PR para `main`. Note também que `.github/workflows/rust-core.yml` ficou sem newline final.

### 3.2 Divergência entre o Dossiê e o repositório

O Dossiê (§8 e §12) diz que o ponto de parada é a barreira de entrada dos validadores (A/B/C/D), **sem decisão**. O repositório, porém, já registra em `DECISIONS.md` e `NOVA-VALIDATOR-RESEARCH.md` que a **direção C (modelo híbrido)** foi aprovada em 16/12/2026. O Dossiê também não menciona: o módulo de identidade, as transações assinadas, a codificação estrita com limites, o `network_id` e os vetores fixos.

- **Risco:** duas fontes de verdade contraditórias. Em seis meses, ninguém saberá qual ler.
- **Ação:** escolher uma fonte de verdade (recomendo `docs/DECISIONS.md` no repositório) e atualizar o Dossiê a partir dela, ou o contrário. Nunca manter os dois divergentes.

### 3.3 O gargalo não é técnico, é de definição de produto

Todo o material existente responde "como construir uma rede" e nenhum responde **"por que alguém usaria a NOVA em vez de Bitcoin, Ethereum ou uma stablecoin"**. O próprio Dossiê exige "diferenciação real" (§3), mas ela não está escrita em lugar nenhum com uma métrica.

- **Risco:** é o modo mais comum de um projeto desses morrer — tecnicamente impecável, sem demanda.
- **Ação:** escrever **uma página** com: (a) usuário-alvo concreto; (b) qual problema ele tem hoje que as redes atuais não resolvem; (c) qual propriedade do protocolo resolve isso; (d) qual número provaria que funcionou. Sem isso, cada decisão técnica posterior é arbitrária.

### 3.4 Privacidade opcional e transferências "inrastreáveis" — o risco jurídico e de projeto maior

O Dossiê registra (§2.6) a intenção de permitir transferências anônimas/inrastreáveis. Isso conflita com três coisas ao mesmo tempo:

1. **Regulatório:** ativos com anonimato forte estão sob pressão crescente em várias jurisdições; exchanges reguladas tendem a não listá-los. Isso afeta liquidez e adoção, não só a lei.
2. **Técnico:** privacidade "opcional" por transação vaza informação pelas pontas (valores de entrada/saída, horários, taxas, endereços de troco). Um conjunto anônimo pequeno oferece privacidade fraca mesmo que a criptografia esteja correta.
3. **De governança:** um recurso desses não pode ser adicionado depois por um mantenedor; precisa nascer no desenho do estado e das transações — e o estado atual (`Transaction { sender, recipient, amount, nonce }`) não tem nenhum campo que permita isso.

- **Ação:** tratar privacidade como **decisão de arquitetura de estado**, não como módulo posterior. Antes de qualquer código, escrever um NIP de privacidade comparando pelo menos: compromissos + provas (estilo shielded pool), assinaturas de grupo/ring, e "privacidade só na camada de aplicação". Declarar explicitamente os limites jurídicos por jurisdição.

### 3.5 Criptografia pós-quântica: precisa entrar agora ou nunca

O Dossiê pede resistência a computadores quânticos (§2.7). O código atual usa Ed25519 (32 bytes de chave, 64 de assinatura). ML-DSA (Dilithium) tem assinaturas na casa de **2,4–3,3 KB** e chaves públicas de ~1,3 KB; SLH-DSA é maior ainda. Isso muda: tamanho de transação, tamanho de bloco, custo de verificação, e a própria estrutura do formato de assinatura.

- **Risco:** se o formato de transação for congelado com Ed25519, a migração pós-quântica será uma mudança incompatível de consenso — a mais difícil que existe.
- **Ação:** já existe `signed_transaction_codec.rs`, então o custo de agir agora é baixo: incluir um **campo de algoritmo/versão de assinatura** no formato (agilidade criptográfica) e testar um caminho híbrido Ed25519 + ML-DSA em paralelo, medindo tamanho e custo. Não é adotar; é não se fechar.

### 3.6 O problema de Sybil/concentração está identificado, mas não tem defesa escolhida

A pesquisa está correta: teto por chave é contornável, reputação isolada não resiste a Sybil, peso sublinear por chave premia fragmentação. Mas a conclusão "precisamos agregar por operador" esbarra em: **uma rede permissionless não consegue identificar operadores sem uma autoridade de identidade**, e isso destrói privacidade e permissionlessness.

- **O que falta:** uma decisão explícita entre três posturas possíveis, cada uma com custo:
  - **(i) Aceitar concentração** e mitigá-la por transparência + normas sociais (modelo Bitcoin/Ethereum de fato).
  - **(ii) Introduzir alguma forma de identidade/certificação de operador** (custo: permissão, exclusão, jurisdição).
  - **(iii) Desenhar o consenso para que concentração seja menos lucrativa** (ex.: comitês rotativos com seleção imprevisível e custo de troca de identidade), aceitando complexidade alta.
- **Ação:** antes de qualquer simulador, escrever qual dessas posturas a NOVA adota como hipótese de trabalho. Sem isso, o simulador não tem o que medir.

### 3.7 A governança ainda não tem nada de vinculante — e o relógio corre

`GOVERNANCE-DRAFT.md` é honesto: nenhum quórum, peso, conselho ou mecanismo de veto aprovado. O problema é temporal: **enquanto o fundador é a única pessoa com permissão administrativa no repositório, "governança comunitária" é intenção, não fato.** Quanto mais tempo passa, mais difícil é transferir poder sem que a transferência pareça cosmética.

- **Ação sugerida (não aprovada):** definir, com data, um primeiro marco concreto e verificável de descentralização — por exemplo, "o repositório terá N mantenedores independentes com permissão de merge até [data], e o fundador não terá permissão de push direto em `main`". Um marco com data vale mais que dez páginas de princípios.

### 3.8 Ausência de plano de divulgação responsável de vulnerabilidades

O `ROADMAP.md` (Fase 0) e o `CONTRIBUTING.md` citam "divulgação responsável", mas não existe `SECURITY.md` com canal, prazo de resposta e escopo. Para um projeto que quer ser levado a sério por revisores externos, é um arquivo de dez linhas que muda a percepção de maturidade.

---

## 4. Sequência recomendada (proposta, não aprovada)

**Semana 1 — higiene e coerência**
1. Commitar o trabalho pendente em commits temáticos assinados (`-s`) e abrir PR para `main`.
2. Unificar Dossiê e repositório numa única fonte de verdade; atualizar o Dossiê com o que já existe em código.
3. Criar `SECURITY.md` (canal, prazos, escopo).

**Semana 2 — a página que falta**
4. Escrever a "página de diferenciação": usuário-alvo, problema, propriedade do protocolo, métrica de sucesso.

**Semanas 3–4 — decisões que travam o resto**
5. NIP de privacidade (compara as três famílias e declara limites jurídicos).
6. Adicionar agilidade criptográfica ao formato de transação e medir um caminho híbrido Ed25519 + ML-DSA em laboratório.
7. Escolher a postura de trabalho sobre Sybil/concentração (i, ii ou iii) — isso libera o simulador.

**Depois**
8. Simulador reprodutível de stake/peso/fragmentação (o que os documentos já pedem há dois dias).
9. Definição concreta do consenso híbrido e do componente BFT.
10. Parâmetros monetários, reserva de desenvolvimento, taxas.

---

## 5. O que eu não afirmo

- Não afirmo que a NOVA é segura, escalável ou inovadora. Nada foi auditado por terceiros.
- Não afirmo que as opções de privacidade ou pós-quânticas acima são as melhores; são as famílias que precisam ser comparadas com fontes primárias antes de qualquer escolha.
- Não transformo nenhuma sugestão deste documento em decisão. Cada item numerado continua pendente até registro explícito em `docs/DECISIONS.md`.
