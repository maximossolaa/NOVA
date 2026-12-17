//! NOVA concentration simulator — single scenario.
//!
//! Usage:
//!   node --experimental-strip-types sim/run.mjs [--family cappedCost] [--dist zipf] [--operators 200]
//!                    [--committee 64] [--rounds 5000] [--attacker 0.33]
//!                    [--cap 0.01] [--instance-cost 0.0005] [--sweep 1,2,5,10,25,50,100]
//!
//! Run `node sim/run.mjs --help` for the full list.

import { parseCommon, fmt, pct } from "./src/args.ts";
import { runScenario } from "./src/scenario.ts";

const argv = process.argv.slice(2);

if (argv.includes("--help")) {
  console.log(`NOVA — simulador de concentração e fragmentação

Uso: node --experimental-strip-types sim/run.mjs [opções]

  --family <linear|capped|cappedCost|sqrt>  família de peso (padrão: cappedCost)
  --dist <uniform|zipf|pareto|dominant>     distribuição de stake (padrão: zipf)
  --operators <n>        operadores honestos (padrão: 200)
  --committee <k>        tamanho do comitê (padrão: 64)
  --rounds <n>           rodadas simuladas (padrão: 5000)
  --attacker <fração>    stake do atacante (padrão: 0.33)
  --cap <fração>         teto de stake efetivo por instância (padrão: 0.01)
  --instance-cost <c>    custo por instância por rodada, em fração do reward pool (padrão: 0.0005)
  --reward-pool <r>      recompensa total por rodada (padrão: 1)
  --operational-cost <c> custo fixo por operador por rodada (padrão: 0)
  --sweep <lista>        instâncias do atacante a testar (padrão: 1,2,5,10,25,50,100)
  --shape <equal|uneven> forma da divisão do atacante (padrão: uneven)
  --honest-instances <n> instâncias por operador honesto (padrão: 1)
  --seed <n>             semente (padrão: 20261217)

Este simulador NÃO prova segurança. Ver docs/SIMULADOR-CONCENTRACAO-ESPECIFICACAO.md.`);
  process.exit(0);
}

const { args, family } = parseCommon(argv);

const result = runScenario(
  {
    seed: args.seed,
    distribution: args.distribution,
    operatorCount: args.operators,
    attackerShare: args.attacker,
    honestInstances: args.honestInstances,
    attackerInstanceSweep: args.sweep,
    attackerShape: args.shape,
    weightFamily: family,
    cap: args.cap,
    committeeSize: args.committee,
    rounds: args.rounds,
    rewardPool: args.rewardPool,
    instanceCost: args.instanceCost,
    operationalCost: args.operationalCost,
  },
  { breakEvenTolerance: 1e-12, smallOperatorThreshold: 0.005 },
);

console.log("NOVA — simulação de concentração");
console.log("=".repeat(64));
console.log(`semente:            ${args.seed}`);
console.log(`distribuição:       ${args.distribution}`);
console.log(`operadores:         ${args.operators} honestos + atacante ${pct(args.attacker)}`);
console.log(`família de peso:    ${family}`);
console.log(`teto por instância: ${pct(args.cap)}`);
console.log(`custo por instância:${fmt(args.instanceCost, 6)} (por rodada)`);
console.log(`comitê:             ${result.effectiveCommitteeSize} de ${result.eligibleInstances} instâncias elegíveis`);
console.log(`rodadas:            ${args.rounds}`);
console.log("-".repeat(64));

const a = result.attackerBest;
if (a) {
  console.log("ATACANTE");
  console.log(`  melhor divisão:   ${a.instances} instâncias`);
  console.log(`  stake:            ${pct(a.stake)}`);
  console.log(`  poder médio:      ${pct(a.power)}`);
  console.log(`  alavancagem:      ${fmt(a.leverage, 3)}  ${a.leverage > 1 ? "← acima do capital" : "← no capital ou abaixo"}`);
  console.log(`  lucro por rodada: ${fmt(a.profit, 6)}`);
  console.log(`  fragmentar compensa? ${result.splittingProfitable ? "SIM — a postura falha neste cenário" : "não"}`);
} else {
  console.log("ATACANTE: nenhum (--attacker 0)");
}

console.log("-".repeat(64));
console.log("CONCENTRAÇÃO (por operador, sobre poder de comitê)");
console.log(`  Nakamoto 1/3:     ${result.concentration.nakamotoThird}`);
console.log(`  Nakamoto 1/2:     ${result.concentration.nakamotoHalf}`);
console.log(`  HHI do poder:     ${fmt(result.concentration.hhi, 5)}`);
console.log(`  Gini do stake:    ${fmt(result.concentration.giniStake, 4)}`);
console.log(`  Gini do poder:    ${fmt(result.concentration.giniPower, 4)}`);

console.log("-".repeat(64));
console.log("INCLUSÃO (operadores pequenos, ≤ 0,5% do stake)");
console.log(`  ativos:           ${result.inclusion.activeOperators} de ${result.inclusion.totalOperators}`);
console.log(`  pequenos ativos:  ${result.inclusion.smallOperatorsActive} de ${result.inclusion.smallOperators}`);
console.log(`  sobrevivência:    ${pct(result.inclusion.survivalRate)}`);
console.log(`  piso de entrada:  ${result.inclusion.entryFloor === Infinity ? "∞ (ninguém lucra)" : pct(result.inclusion.entryFloor)}`);

console.log("-".repeat(64));
const top = [...result.economics].sort((x, y) => y.power - x.power).slice(0, 5);
console.log("TOP 5 OPERADORES POR PODER");
for (const row of top) {
  console.log(
    `  #${String(row.operator).padEnd(4)} stake ${pct(row.stake).padStart(7)}  poder ${pct(row.power).padStart(7)}` +
      `  alav. ${fmt(row.power / (row.stake || 1), 3).padStart(6)}  instâncias ${row.instances}`,
  );
}

console.log("=".repeat(64));
console.log("Simulação não é prova de segurança. Nenhum parâmetro é decisão de protocolo.");
