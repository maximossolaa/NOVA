# NOVA — Pesquisa de hash e serialização canônica

**Data:** 16/12/2026  
**Estado:** pesquisa preliminar; nenhuma função hash ou codificação foi aprovada para o protocolo.  
**Escopo:** preparar uma decisão futura sobre identificadores criptográficos de blocos.

## 1. Por que a serialização vem antes do hash

Uma função hash recebe bytes, não estruturas abstratas. Dois nós precisam produzir exatamente a mesma sequência de bytes para o mesmo bloco. Se cada implementação serializar os campos de modo diferente, elas calcularão identificadores diferentes mesmo quando os dados aparentes forem iguais.

Portanto, NOVA não deve calcular o identificador de um bloco diretamente a partir de JSON genérico ou da representação interna de uma linguagem sem regras normativas.

Antes de implementar o hash, a especificação precisa fixar:
- versão do formato e domínio de hash;
- ordem dos campos;
- representação de inteiros e comprimentos;
- codificação de texto e normalização, ou proibição de texto onde possível;
- representação inequívoca de campos opcionais;
- limites máximos e validação de entradas;
- ordenação e codificação das transações;
- exclusão do próprio identificador do conteúdo que será hasheado.

## 2. Alternativas de função hash

### SHA-256 (família SHA-2)
- Padronizado no NIST FIPS 180-4.
- Saída de 256 bits.
- Ecossistema amplo, longa adoção e suporte em bibliotecas e ferramentas.
- Boa opção conservadora para interoperabilidade.
- Não oferece, por si só, uma solução para serialização, assinaturas ou consenso.

### SHA3-256 (família SHA-3)
- Padronizado no NIST FIPS 202.
- Saída de 256 bits.
- Construção baseada em Keccak, diferente da construção Merkle–Damgård usada pelo SHA-2.
- Oferece diversidade estrutural em relação ao SHA-2.
- A padronização não significa automaticamente que seja mais seguro ou mais adequado para NOVA; desempenho e ecossistema precisam ser avaliados no ambiente-alvo.

### BLAKE3
- Projeto moderno com saída padrão de 256 bits.
- Estrutura em árvore e paralelismo interno; implementação oficial disponível em Rust.
- Os autores publicam especificação, racional de projeto e vetores de teste.
- Forte candidato quando desempenho e processamento paralelo forem importantes.
- Não é uma função da família FIPS SHA-2/SHA-3 validada pelo NIST CAVP; isso pode importar em ambientes com exigências específicas de conformidade.
- Alegações de desempenho publicadas pelos autores devem ser reproduzidas em benchmarks independentes e no hardware relevante para a rede.

## 3. Comparação preliminar

| Critério | SHA-256 | SHA3-256 | BLAKE3 |
|---|---|---|---|
| Saída padrão considerada | 256 bits | 256 bits | 256 bits |
| Padronização NIST FIPS | Sim, FIPS 180-4 | Sim, FIPS 202 | Não |
| Construção | SHA-2 | Keccak / sponge | Árvore baseada em BLAKE2 |
| Ecossistema | Muito amplo | Amplo e padronizado | Crescente; crate oficial Rust |
| Paralelismo interno | Limitado para uma única mensagem | Não é o principal diferencial | Forte |
| Ponto forte | Compatibilidade e adoção | Diversidade estrutural e padrão formal | Desempenho e paralelismo |
| Questão para NOVA | É a escolha conservadora suficiente? | O benefício de diversidade compensa? | O desempenho compensa menor padronização formal? |

Esta tabela não é uma classificação de segurança nem substitui revisão criptográfica.

## 4. Serialização determinística: candidato a investigar

O RFC 8949 define CBOR e requisitos de codificação determinística. Entre eles estão usar a serialização preferida, evitar comprimentos indefinidos e ordenar chaves de mapas de forma determinística.

CBOR determinístico é um candidato de pesquisa, não uma escolha aprovada. NOVA ainda precisaria definir um perfil restrito: tipos permitidos, campos obrigatórios, tags, limites, tratamento de texto, versão e regras específicas para blocos e transações. Uma codificação binária própria também é possível, mas exigiria especificação e vetores de conformidade igualmente rigorosos.

## 5. Recomendação provisória de engenharia

Não introduzir hashing ainda. Primeiro comparar:
1. CBOR determinístico com perfil NOVA restrito;
2. codificação binária própria, versionada e com campos de comprimento fixo ou explicitamente delimitados.

Depois de escolher e documentar a codificação, implementar os três hashes atrás de uma interface experimental e medir:
- resultados contra vetores oficiais;
- desempenho em blocos pequenos e grandes;
- custo em hardware modesto;
- consistência entre implementações;
- comportamento em atualizações de versão.

A decisão de protocolo deve incluir separação de domínio (por exemplo, distinguir hash de bloco de hash de transação), versão explícita e vetores de teste públicos.

## 6. Conclusão e estado das decisões

- **Não aprovado:** SHA-256, SHA3-256 ou BLAKE3 como hash definitivo.
- **Não aprovado:** CBOR determinístico ou serialização binária própria.
- **Não implementar ainda:** identificador criptográfico de bloco.
- **Próxima etapa:** especificar requisitos e comparar formalmente os dois caminhos de serialização; em seguida, construir protótipo comparativo com vetores de teste.

## Fontes primárias

- NIST FIPS 180-4 — Secure Hash Standard: https://csrc.nist.gov/pubs/fips/180-4/upd1/final
- NIST FIPS 202 — SHA-3 Standard: https://csrc.nist.gov/pubs/fips/202/final
- NIST CAVP — Secure Hashing: https://csrc.nist.gov/projects/cryptographic-algorithm-validation-program/secure-hashing
- RFC 8949 — Concise Binary Object Representation (CBOR), especialmente seção 4.2: https://www.rfc-editor.org/rfc/rfc8949.html
- Implementação e especificação oficial BLAKE3: https://github.com/BLAKE3-team/BLAKE3
- Documento técnico BLAKE3: https://github.com/BLAKE3-team/BLAKE3-specs
