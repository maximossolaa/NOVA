# NOVA — simulador de concentração de validadores

Ferramenta de pesquisa. **Nada aqui é regra de protocolo.** Mede se a Postura III
(teto de stake + custo por instância, sem identificação de operador) realmente impede
que acumular ou fragmentar stake compre poder de consenso.

- Especificação e critérios: `docs/SIMULADOR-CONCENTRACAO-ESPECIFICACAO.md`
- Resultados: `docs/SIMULADOR-CONCENTRACAO-RESULTADOS.md`

## Como rodar

Usa o Node que vem com o app; não há dependências para instalar.

```sh
node --experimental-strip-types sim/run.mjs --help
node --experimental-strip-types sim/run.mjs --family cappedCost --attacker 0.33
node --experimental-strip-types sim/sweep.ts --rounds 2000
node --experimental-strip-types --test sim/tests/sim.test.ts
```

## Famílias de peso

| Família | Peso da instância | Serve para |
|---|---|---|
| `linear` | `s` | baseline: PoS clássico |
| `capped` | `min(s, teto)` | teto puro, sem custo |
| `cappedCost` | `min(s, teto)` + custo por instância | a hipótese da Postura III |
| `sqrt` | `√s` | reproduz o efeito conhecido de fragmentação |

## O que mede

- **alavancagem** = poder médio ÷ fração de stake. Acima de 1 significa que o operador
  ganhou poder além do capital.
- **Nakamoto** = menor número de operadores com ≥ 1/3 do poder.
- **HHI** e **Gini** do poder.
- **sobrevivência** dos operadores pequenos (lucro ≥ 0).
- **piso de entrada**: menor stake lucrativa.

## Limites

Assume sorteio uniforme e não enviesável. Não modela delegação, slashing, liveness nem
reputação. Simulação não é prova de segurança.

## Opção 5 — identificação opcional

```sh
node --experimental-strip-types sim/opcao5.ts --rounds 1500
```

Compara, a stake igual, um operador que declara as suas instâncias (teto agregado) com um
que não declara (teto por instância). Resultado em
`docs/OPCAO-5-IDENTIFICACAO-OPCIONAL.md` §7: o regime privado domina o identificado, e o
critério 5 (identificar não pode render mais poder) falha ao contrário — identificar
**reduz** o poder.
