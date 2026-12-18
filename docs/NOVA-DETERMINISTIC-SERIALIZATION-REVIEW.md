# NOVA — Avaliação de serialização determinística

**Data:** 16/12/2026  
**Estado:** análise técnica; nenhuma serialização foi aprovada para o protocolo.

## 1. Objetivo

Definir como todos os nós NOVA transformarão um mesmo bloco lógico na mesma sequência de bytes. Essa regra é pré-requisito para calcular identificadores de bloco, assinar mensagens e alcançar consenso determinístico.

## 2. Requisitos obrigatórios

Qualquer solução escolhida deverá garantir:

1. Uma única representação válida para cada valor aceito.
2. Ordem de campos e coleções explicitamente definida.
3. Tipos numéricos e limites fixados; sem ponto flutuante para valores monetários.
4. Campos opcionais com representação inequívoca.
5. Rejeição de campos desconhecidos ou duplicados, conforme política de versão.
6. Limites máximos de tamanho, profundidade e quantidade de itens.
7. Versão de formato explícita.
8. Vetores de conformidade públicos, incluindo bytes esperados.
9. Regras idênticas para todas as implementações.
10. Separação entre bytes de transporte e bytes exatos usados em hashes/assinaturas.

## 3. Opção A — CBOR determinístico (RFC 8949)

O RFC 8949, seção 4.2.1, define requisitos centrais: serialização preferida, ausência de itens de comprimento indefinido e ordenação lexicográfica byte a byte das chaves de mapas já codificadas.

**Vantagens**
- Formato binário padronizado e interoperável.
- Regras determinísticas existentes, reduzindo a quantidade de formato básico a inventar.
- Tipos e estruturas disponíveis em várias linguagens.
- Adequado para mensagens estruturadas e extensibilidade controlada.

**Riscos e custos**
- O protocolo ainda precisa definir um perfil restrito; “usar CBOR” sozinho não basta.
- Bibliotecas podem diferir em suporte e validação de codificações não determinísticas.
- Tags, texto, números grandes, mapas e campos desconhecidos exigem política explícita.
- É necessário testar que decoders rejeitem representações alternativas, em vez de apenas decodificar e normalizar silenciosamente.

**Perfil mínimo a investigar**
- Apenas inteiros, bytes, arrays e mapas com chaves inteiras fixas; avaliar se texto é realmente necessário.
- Proibir floats, tags não autorizadas e comprimentos indefinidos.
- Exigir codificação preferida e ordenação determinística do RFC 8949 §4.2.1.
- Definir IDs numéricos estáveis para campos.
- Definir limites e comportamento de versões.
- Validar que a entrada recebida já está na forma determinística exigida.

## 4. Opção B — Formato binário próprio

**Vantagens**
- Controle completo sobre layout, tamanho e validação.
- Pode reduzir overhead e simplificar campos fixos.
- Menor superfície de tipos e ambiguidades se o formato for pequeno.

**Riscos e custos**
- NOVA passa a manter uma especificação binária própria.
- É necessário resolver delimitação, versionamento, campos opcionais, extensibilidade e compatibilidade.
- Erros de parser podem causar divergência de consenso ou vulnerabilidades.
- Implementações independentes exigem mais documentação e vetores de teste.

**Perfil mínimo a investigar**
- Magic/version prefix.
- Campos em ordem fixa.
- Inteiros em largura e endianess fixas.
- Comprimentos explícitos e limitados para campos variáveis.
- Codificação explícita de opções (tag + payload, ou bitmap definido).
- Regras para extensões e rejeição de bytes finais não consumidos.

## 5. Comparação qualitativa

| Critério | CBOR determinístico restrito | Binário próprio |
|---|---|---|
| Padrão externo | Sim, RFC 8949 | Não |
| Controle sobre layout | Alto, via perfil | Total |
| Interoperabilidade inicial | Potencialmente melhor | Depende da especificação NOVA |
| Complexidade do parser | Biblioteca + validação rigorosa | Parser e formato próprios |
| Extensibilidade | Recursos existentes, precisam ser restringidos | Precisa ser projetada |
| Risco de divergência | Ainda existe se o perfil for incompleto | Ainda existe se a especificação for incompleta |
| Benchmark necessário | Sim | Sim |

## 6. Testes que devem existir antes da adoção

- Mesmo objeto lógico produz bytes idênticos em duas implementações independentes.
- Decodificar e re-encodar não altera os bytes válidos.
- Codificações não determinísticas são rejeitadas.
- Campos duplicados, desconhecidos, truncados e fora de ordem têm resultado especificado.
- Valores no limite e acima do limite são testados.
- Bytes extras no final são rejeitados.
- Vetores cobrem bloco gênese, bloco vazio, bloco com transações e campos opcionais.
- Testes diferenciais e fuzzing do parser.
- Vetores versionados permanecem estáveis entre releases.

## 7. Conclusão provisória

CBOR determinístico restrito é o candidato mais pragmático para prototipagem comparativa por já possuir regras normativas de codificação. Isso não equivale a aprovar CBOR para o consenso NOVA. Um formato binário próprio permanece uma alternativa válida se benchmarks e requisitos justificarem o custo de manter uma especificação própria.

**Recomendação para a próxima etapa:** implementar um protótipo isolado de serialização CBOR restrita, sem integrá-lo ainda ao identificador de bloco, e criar vetores de conformidade. Em paralelo, manter uma especificação mínima de formato binário para comparação justa.

## 8. Fontes

- RFC 8949, seção 4.2 — Deterministically Encoded CBOR: https://www.rfc-editor.org/rfc/rfc8949.html
- NIST Hash Functions overview (FIPS 180-4 e FIPS 202): https://csrc.nist.gov/projects/hash-functions
