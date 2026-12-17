## O que este PR faz

Traz para `main` o trabalho que existia apenas na branch `prototype/rust-core`, em cinco commits temáticos:

| Commit | Conteúdo |
|---|---|
| `173ff26` | Decodificação CBOR estrita com limites de recurso + testes adversariais e de propriedade |
| `0f023f1` | Identidade Ed25519 experimental (CSPRNG do SO, zeroização, assinatura com domínio, endereço `nova:`) |
| `5d64fb0` | Transação assinada com `network_id`, codec CBOR determinístico e domínio de hash próprio |
| `4309a8d` | CI: `cargo fmt --check` e `cargo clippy -D warnings` |
| `089ffec` | Revisão técnica do estado do projeto (`docs/REVISAO-TECNICA-2026-12-17.md`) |

## Como foi testado

- `cargo fmt --all -- --check` — sem diferenças
- `cargo clippy --workspace --all-targets -- -D warnings` — sem avisos
- `cargo test --workspace` — 202 testes, 0 falhas

## Riscos e limitações

- Nada aqui é especificação final de protocolo nem software de produção.
- Não há saldos, estado, execução, taxas, consenso, rede P2P ou armazenamento.
- A referência de bloco pai continua sendo uma string opaca, não um hash verificado.
- O endereço `nova:...`, o formato de assinatura e o schema CBOR são experimentais e podem mudar de forma incompatível.
- Nenhum fundo real deve ser associado a este código.

## Decisões de protocolo

Este PR não aprova nenhuma decisão de protocolo. O registro continua sendo `docs/DECISIONS.md`, e as pendências listadas em `docs/REVISAO-TECNICA-2026-12-17.md` seguem em aberto.

## Rastreabilidade

Commits assinados com DCO (`git commit -s`) e trailer `Co-Authored-By` para a assistência de IA usada na redação do código.
