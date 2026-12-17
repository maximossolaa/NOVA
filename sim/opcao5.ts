//! NOVA — option 5 (optional operator identification) simulator.
//!
//! Question: does giving a declared operator an aggregate cap, while an undeclared
//! one stays on a per-instance cap, remove the incentive to fragment — without
//! making identification more profitable than staying private?
//!
//! Usage:
//!   node --experimental-strip-types sim/opcao5.ts [--rounds 2000] [--seed 20261217]
//!
//! The comparison is always at *equal stake*: an honest operator with the same
//! fraction of stake as the attacker, declaring or not. Comparing an operator with
//! a different stake would measure the stake, not the regime.

import { fmt, pct } from "./src/args.ts";
import { Rng } from "./src/rng.ts";
import { buildPopulation } from "./src/population.ts";
import { averagePower, accumulatePower } from "./src/weighting.ts";
import { declareGroups, regimeEconomics, regimeWeights } from "./src/regimes.ts";
import type { RegimeOptions } from "./src/regimes.ts";

const argv = process.argv.slice(2);
const flag = (name: string, fallback: string): string => {
  const index = argv.indexOf(name);
  return index >= 0 && argv[index + 1] !== undefined ? argv[index + 1] : fallback;
};

const seed = Number(flag("--seed", "20261217"));
const rounds = Number(flag("--rounds", "2000"));
const committee = Number(flag("--committee", "64"));
const operators = Number(flag("--operators", "200"));
const alpha = Number(flag("--attacker", "0.33"));
const instanceCap = Number(flag("--instance-cap", "0.01"));

const AGGREGATE_CAPS = [0.02, 0.05, 0.10];
const ID_COSTS = [0, 0.005, 0.02];
const GROUPINGS = [1, 3, 10];

interface Outcome {
  power: number;
  leverage: number;
  bonded: number;
  expectedSlash: number;
}

/**
 * Runs one configuration.
 *
 * `subject` is "attacker" for the modelled adversary or "honest" for an honest
 * operator holding the same stake. Both are treated identically by the protocol;
 * the difference is only what the honest one declares.
 */
function measure(
  subject: "attacker" | "honest",
  instances: number,
  declares: boolean,
  groupings: number,
  regime: RegimeOptions,
): Outcome {
  const rng = new Rng(seed);
  const population = buildPopulation({
    rng,
    distribution: "zipf",
    operatorCount: operators,
    attackerShare: alpha,
    honestInstances: instances,
    attackerSplit: { instances, shape: "uneven" },
    softCap: instanceCap,
  });

  const attackerId = population.operators.find((operator) => operator.attacker)?.id ?? -1;
  const declared = [];

  // Honest operators other than the subject never declare: the subject is the only
  // one whose regime is under test, so its power is not diluted by others' choices.
  const subjectId = subject === "attacker" ? attackerId : 0;
  if (declares) {
    const indices = population.instances
      .map((instance, index) => (instance.operator === subjectId ? index : -1))
      .filter((index) => index >= 0);
    declared.push(...declareGroups(subjectId, indices, groupings, false));
  }

  const weights = regimeWeights(population.instances, declared, regime);
  const drawRng = new Rng(seed ^ 0x5bf03635);
  const power = averagePower(
    accumulatePower(drawRng, population.instances, weights, committee, rounds),
  );
  const subjectPower = power.get(subjectId) ?? 0;
  const economics = regimeEconomics(
    declared.filter((group) => group.operator === subjectId),
    regime,
  );

  return {
    power: subjectPower,
    leverage: alpha > 0 ? subjectPower / alpha : 0,
    bonded: economics.bonded,
    expectedSlash: economics.expectedSlash,
  };
}

console.log("NOVA — opção 5: identificação opcional de operador");
console.log("=".repeat(80));
console.log(`semente ${seed} | ${operators} honestos | comitê ${committee} | ${rounds} rodadas`);
console.log(`stake do sujeito ${pct(alpha)} | teto por instância ${pct(instanceCap)}`);
console.log("=".repeat(80));

for (const aggregateCap of AGGREGATE_CAPS) {
  for (const idCost of ID_COSTS) {
    const regime: RegimeOptions = {
      aggregateCap,
      instanceCap,
      idCost,
      detectionProbability: 0.1,
    };

    console.log(
      `\nTeto agregado ${pct(aggregateCap)} | custo de identificação ${fmt(idCost, 4)}`,
    );
    console.log("-".repeat(80));

    for (const instances of [1, 10, 100]) {
      const honestDeclared = measure("honest", instances, true, 1, regime);
      const honestPrivate = measure("honest", instances, false, 0, regime);
      const attackerPrivate = measure("attacker", instances, false, 0, regime);

      console.log(
        `  ${String(instances).padStart(3)} inst. | honesto identificado ${pct(honestDeclared.power).padStart(7)}` +
          ` | honesto privado ${pct(honestPrivate.power).padStart(7)}` +
          ` | atacante privado ${pct(attackerPrivate.power).padStart(7)}`,
      );
    }

    console.log("  estratégias do atacante (100 instâncias):");
    let best = { groupings: 0, power: 0, bonded: 0 };
    for (const groupings of GROUPINGS) {
      const outcome = measure("attacker", 100, true, groupings, regime);
      console.log(
        `    ${String(groupings).padStart(2)} grupo(s): poder ${pct(outcome.power).padStart(7)}` +
          ` | apostado ${fmt(outcome.bonded, 4).padStart(8)}` +
          ` | esperado perdido ${fmt(outcome.expectedSlash, 5)}`,
      );
      if (outcome.power > best.power) best = { groupings, power: outcome.power, bonded: outcome.bonded };
    }

    const honestIdentified = measure("honest", 100, true, 1, regime);
    const honestPrivate = measure("honest", 100, false, 0, regime);
    const attackerBest = Math.max(best.power, measure("attacker", 100, false, 0, regime).power);

    const criterion1 = attackerBest <= alpha + 1e-9;
    const criterion5 = Math.abs(honestIdentified.power - honestPrivate.power) <= 0.01;

    console.log("-".repeat(80));
    console.log(
      `  melhor poder do atacante: ${pct(attackerBest)} (stake ${pct(alpha)}) → critério 1: ${criterion1 ? "OK" : "FALHA"}`,
    );
    console.log(
      `  identificado ${pct(honestIdentified.power)} vs privado ${pct(honestPrivate.power)} → critério 5: ${criterion5 ? "OK" : "FALHA"}`,
    );
  }
}

console.log("\n" + "=".repeat(80));
console.log("Simulação não é prova de segurança. Nenhum parâmetro é decisão de protocolo.");
