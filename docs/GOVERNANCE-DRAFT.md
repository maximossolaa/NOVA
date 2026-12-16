# Governança de desenvolvimento — modelo híbrido em elaboração

**Status: direção escolhida para desenvolvimento do processo em 16/12/2026. Este documento ainda é um rascunho; não é regra vinculante do protocolo nem prova de descentralização já implementada.**

## 1. Direção escolhida

A NOVA seguirá um modelo híbrido de governança de desenvolvimento:

- **Mantenedores técnicos** avaliam qualidade, segurança, testes, manutenção e compatibilidade das contribuições.
- **Comunidade** participa da deliberação sobre mudanças relevantes no protocolo por meio de propostas públicas, discussão fundamentada e sinalização.
- **Implementação e adoção** são etapas distintas da deliberação: aprovar uma proposta não significa que todos os nós atualizarão automaticamente.

A finalidade é separar competência técnica de autoridade sobre as regras da rede. Nenhuma função de mantenedor ou condição de fundador deve, por si só, conceder poder unilateral e permanente para mudar o protocolo.

## 2. Escopo das decisões

### 2.1 Mudanças de desenvolvimento

Correções locais, documentação, testes, ferramentas e melhorias que não alterem regras de consenso ou comportamento econômico podem seguir revisão técnica normal, com critérios públicos e histórico verificável.

### 2.2 Mudanças relevantes do protocolo

Devem passar por uma NOVA Improvement Proposal (NIP), especialmente mudanças que afetem:

- regras de consenso, finalidade ou validação;
- emissão, oferta, taxas ou distribuição;
- recompensas, staking, delegação ou penalidades;
- segurança, privacidade ou requisitos de participação;
- compatibilidade entre versões e regras de atualização.

A classificação de uma mudança como relevante deve ser justificada publicamente. Em caso de dúvida razoável, deve-se usar o processo de NIP. Use o [modelo de NIP](NIP-TEMPLATE.md) para estruturar a proposta.

## 3. Fluxo proposto para NIPs

1. **Rascunho:** autor publica problema, motivação, proposta, alternativas, impactos e riscos.
2. **Discussão pública:** comunidade pode questionar, apoiar, propor alterações ou apresentar objeções fundamentadas.
3. **Revisão técnica independente:** revisores avaliam segurança, viabilidade, economia, descentralização, privacidade, desempenho e compatibilidade.
4. **Revisão e sinalização comunitária:** a proposta registra apoio, oposição, abstenções e argumentos. A sinalização não deve ser confundida com uma votação vinculante até que critérios de participação e resistência à captura sejam definidos.
5. **Decisão de estágio:** a NIP pode ser rejeitada, adiada, revisada, aceita para pesquisa, aceita para protótipo ou avançar para especificação e implementação.
6. **Implementação e testes:** código deve ser revisado, testado e, quando aplicável, executado em testnet pública.
7. **Adoção:** a proposta deve explicar como operadores, usuários, validadores e implementações independentes poderão avaliar e adotar a atualização. Mudanças incompatíveis devem explicitar riscos de divisão da rede.

Nenhuma etapa deve ser tratada como aprovação automática da seguinte.

## 4. Papel dos mantenedores técnicos

Mantenedores podem:

- organizar revisões e solicitar mudanças;
- verificar testes, documentação, qualidade e segurança;
- integrar alterações dentro do escopo técnico delegado;
- recusar contribuições que violem critérios publicados, explicando os motivos;
- recomendar que uma proposta avance, seja revisada ou seja rejeitada.

Mantenedores não podem usar a revisão de código para aprovar unilateralmente uma alteração relevante do protocolo. A função de mantenedor não equivale a propriedade da rede nem a autoridade política irrestrita.

## 5. Papel da comunidade

A comunidade deve poder:

- propor NIPs e melhorias;
- participar das discussões sem precisar de autorização do fundador;
- apresentar análises, críticas e implementações alternativas;
- acompanhar justificativas, revisões, sinalizações e resultados;
- contestar conflitos de interesse e decisões procedimentais.

Ainda será necessário definir como reconhecer participação legítima sem permitir que riqueza, quantidade de endereços, identidades falsas ou coordenação concentrada capturem o processo.

## 6. Fundador e independência

O fundador inicial pode contribuir, pesquisar, documentar e defender suas ideias em igualdade de transparência com os demais participantes. A direção escolhida é que o projeto não dependa de sua presença, assinatura, chave administrativa ou autorização exclusiva para continuar.

A estrutura atual do repositório ainda possui permissões administrativas concentradas. A transição para mantenedores independentes, controles compartilhados e infraestrutura reproduzível é trabalho futuro; não se deve confundir a intenção com a implementação já concluída.

## 7. Emergências de segurança

O projeto precisa de um procedimento específico para vulnerabilidades críticas. Qualquer resposta emergencial deve ser limitada ao necessário, documentada, sujeita a revisão posterior e incapaz de se transformar em poder permanente ou chave mestra. Prazos, responsáveis, critérios e limites ainda precisam ser definidos.

## 8. Questões pendentes

- Quem pode atuar como mantenedor e como essa função é concedida, revisada e removida?
- Quais revisões independentes são obrigatórias para cada classe de mudança?
- Como medir participação comunitária sem transformar riqueza em poder?
- Quais quóruns, prazos e critérios de aprovação serão usados nas NIPs?
- Como resolver impasses e conflitos de interesse?
- Como evitar captura por grandes detentores, empresas, validadores ou grupos coordenados?
- Como implementar atualizações, inclusive incompatíveis, sem uma autoridade central?
- Como distribuir chaves de release, builds, pacotes e infraestrutura?
- Como funcionará a resposta emergencial e sua revisão pública?

**Nenhum quórum, peso de voto, conselho, identidade obrigatória ou mecanismo de veto está aprovado neste momento.**
