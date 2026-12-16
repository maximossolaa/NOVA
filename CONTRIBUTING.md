# Como contribuir com a NOVA

A participação é aberta a pessoas interessadas em pesquisa, engenharia, segurança, economia de protocolos, documentação, testes e aplicações.

A NOVA adota como direção de governança um **modelo híbrido**: mantenedores técnicos avaliam a qualidade e a segurança das contribuições; mudanças relevantes nas regras do protocolo passam também por um processo público de proposta e deliberação comunitária. Os detalhes vinculantes desse processo ainda serão desenvolvidos.

## Antes de enviar uma contribuição

1. Leia o `README.md`, `docs/DECISIONS.md` e `docs/GOVERNANCE-DRAFT.md`.
2. Verifique se a ideia já está sendo discutida.
3. Explique o problema antes de propor uma solução.
4. Identifique benefícios, custos, riscos, pressupostos e alternativas.
5. Não descreva uma proposta como decisão aprovada sem registro explícito.

## Tipos de contribuição prioritários

- Pesquisa técnica com fontes primárias.
- Comparações de arquiteturas e protocolos.
- Modelos econômicos reproduzíveis.
- Análise de ameaças e revisão de segurança.
- Documentação e tradução.
- Testes e protótipos que não movimentem fundos reais.

## Fluxo de contribuição

1. **Issue ou discussão:** descreva o problema, a motivação e o resultado pretendido.
2. **Proposta:** para mudanças relevantes, abra uma NOVA Improvement Proposal (NIP) usando o [modelo de NIP](docs/NIP-TEMPLATE.md) e siga o processo em `docs/GOVERNANCE-DRAFT.md`.
3. **Pull Request:** envie a alteração em uma branch própria e explique o que mudou, por quê, como foi testado e quais riscos permanecem.
4. **Revisão técnica:** mantenedores e revisores verificam qualidade, segurança, testes, documentação e compatibilidade com decisões registradas.
5. **Deliberação comunitária:** mudanças que alterem regras, incentivos, segurança, economia ou compatibilidade do protocolo devem passar pelo processo público de NIP. Uma aprovação de revisão de código, sozinha, não aprova uma mudança de protocolo.
6. **Integração e acompanhamento:** o resultado, as justificativas, os testes e eventuais objeções devem permanecer públicos.

Resultados possíveis: aceita para pesquisa, aceita para protótipo, aceita para especificação, aceita para implementação, rejeitada ou adiada. A aceitação de uma etapa não significa aprovação automática das etapas seguintes.

## Autoridade e limites

- Mantenedores técnicos podem solicitar alterações, rejeitar contribuições que não atendam aos critérios publicados e integrar mudanças dentro do escopo técnico delegado.
- Mantenedores não podem, apenas por sua função, alterar unilateralmente regras de consenso, emissão, validação, incentivos ou outras regras centrais do protocolo.
- Mudanças relevantes no protocolo exigem proposta pública, revisão técnica e deliberação comunitária.
- O fundador inicial participa como contribuinte e pode apresentar argumentos, mas não possui veto permanente nem autorização exclusiva prevista neste processo.
- A governança final da rede, os quóruns, os critérios de participação e os mecanismos contra captura ainda não estão definidos. Este documento não afirma que a rede já seja descentralizada.

## Regras de qualidade

- Seja respeitoso e critique ideias, não pessoas.
- Inclua fontes e passos para reproduzir resultados.
- Declare conflitos de interesse relevantes.
- Não publique dados pessoais, segredos, chaves privadas ou vulnerabilidades exploráveis em detalhes antes de coordenar divulgação responsável.
- Não envie código que prometa segurança sem testes e revisão.

## Declaração de origem da contribuição (DCO)

A NOVA adotará o Developer Certificate of Origin (DCO) como mecanismo inicial de confirmação de autoria e direito de submissão, em vez de exigir a transferência de direitos autorais ao fundador.

Ao enviar commits, inclua uma linha de assinatura DCO usando `git commit -s`. O formato é:

`Signed-off-by: Nome Sobrenome <email>`

A assinatura declara que você tem o direito de enviar a contribuição e aceita que ela seja disponibilizada sob a licença aplicável ao conteúdo. Leia `DCO.md` e o texto oficial do DCO antes de assinar. Não assine em nome de outra pessoa.

## Licença das contribuições

Contribuições originais de código-fonte seguem Apache License 2.0, conforme `LICENSE`. Contribuições originais de documentação seguem CC BY 4.0, conforme `LICENSE-DOCS`. O colaborador mantém os direitos autorais que possui sobre sua contribuição; a licença concede ao público os direitos descritos na licença aplicável. Material de terceiros deve ser identificado e só pode ser incluído quando houver autorização e atribuição adequadas.
