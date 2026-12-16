# Perguntas de arquitetura — caderno de pesquisa

Este documento não escolhe tecnologias. Ele lista o que precisa ser respondido antes da implementação de uma rede financeira.

## Consenso híbrido
- Quais mecanismos são combinados e por quê?
- Qual componente propõe/ordena blocos?
- Como ocorre a finalidade?
- Qual o limiar de falhas bizantinas toleradas?
- O que acontece em partições de rede, atrasos e ataques coordenados?
- Como a rede recupera sem autoridade central?

## Validadores e descentralização
- Quais requisitos mínimos de hardware e conectividade?
- Como evitar que stake, capital ou infraestrutura concentrem o conjunto?
- Como tratar operadores que controlam múltiplos validadores?
- Como medir contribuição sem premiar apenas hardware caro?
- Quais são as consequências de caps de influência para segurança BFT?

## Economia
- Qual orçamento de segurança ao longo do tempo?
- Como taxas e emissão financiam validadores?
- Como evitar que emissão decrescente enfraqueça a segurança?
- Como distinguir recompensas de consenso de subsídios a desenvolvimento?
- Como os programas de benefícios são financiados sem emissão ilimitada?

## Privacidade e criptografia
- Quais dados são públicos por padrão?
- Que tipo de privacidade opcional é necessária?
- Como compatibilizar privacidade, auditoria e segurança?
- Quais padrões pós-quânticos são adequados e quais custos introduzem?
- Como migrar algoritmos no futuro?

## Governança e independência
- Como mudanças são propostas, revisadas, testadas e adotadas?
- Como evitar chave mestra ou autoridade unilateral?
- Como manter builds e releases reproduzíveis?
- Como múltiplas implementações independentes podem coexistir?
