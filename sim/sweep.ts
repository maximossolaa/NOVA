//! NOVA concentration simulator — sweep.
//!
//! Runs a grid of scenarios and reports where Postura III holds and where it
//! fails, judged by the four criteria in
//! `docs/SIMULADOR-CONCENTRACAO-ESPECIFICACAO.md` section 6.
//!
//! Usage: node --experimental-strip-types sim/sweep.ts [--rounds 2000] [--seed 20261217] [--family cappedCost]

import { fmt, pct } from "./src/args.ts";
import { runScenario } from "./src/scenario.ts";
import type { WeightFamily } from "./src/weighting.ts";

const argv = process.argv.slice(2);
const flag = (name: string, fallback: string): string => {
  const index = argv.indexOf(name);
  return index >= 0 && argv[index + 1] !== undefined ? argv[index + 1] : fallback;
};

const seed = Number(flag("--seed", "20261217"));
const rounds = Number(flag("--rounds", "2000"));
const family = flag("--family", "cappedCost") as WeightFamily;
const committee = Number(flag("--committee", "64"));
const operators = Number(flag("--operators", "200"));

const CAPS = [0.005, 0.01, 0.02, 0.05];
const COSTS = [0, 0.0001, 0.0005, 0.002];
const ALPHAS = [0.1, 0.2, 0.33, 0.51];
const SWEEP = [1, 2, 5, 10, 25, 50, 100];

interface Row {
  cap: number;
  cost: number;
  alpha: number;
  attackerLeverage: number;
  attackerInstances: number;
  nakamoto: number;
  survival: number;
  splitting: boolean;
  /** Passes all four criteria of the specification. */
  sustainable: boolean;
}

const rows: Row[] = [];

for (const cap of CAPS) {
  for (const cost of COSTS) {
    for (const alpha of ALPHAS) {
      const result = runScenario(
        {
          seed,
          distribution: "zipf",
          operatorCount: operators,
          attackerShare: alpha,
          honestInstances: 1,
          attackerInstanceSweep: SWEEP,
          attackerShape: "uneven",
          weightFamily: family,
          cap,
          committeeSize: committee,
          rounds,
          rewardPool: 1,
          instanceCost: cost,
          operationalCost: 0,
        },
        { breakEvenTolerance: 1e-12, smallOperatorThreshold: 0.005 },
      );

      const leverage = result.attackerBest?.leverage ?? 0;
      const row: Row = {
        cap,
        cost,
        alpha,
        attackerLeverage: leverage,
        attackerInstances: result.attackerBest?.instances ?? 0,
        nakamoto: result.concentration.nakamotoThird,
        survival: result.inclusion.survivalRate,
        splitting: result.splittingProfitable,
        sustainable:
          leverage <= 1 + 1e-9 &&
          result.concentration.nakamotoThird >= 10 &&
          result.inclusion.survivalRate >= 0.8,
      };
      rows.push(row);
      process.stdout.write(".");
    }
  }
}

process.stdout.write("\n\n");

const header = [
  "teto".padStart(6),
  "custo".padStart(9),
  "α".padStart(6),
  "alav.".padStart(7),
  "inst.".padStart(6),
  "Nakamoto".padStart(9),
  "sobrev.".padStart(8),
  "III?".padStart(6),
].join("  ");

console.log("NOVA — varredura de concentração");
console.log("=".repeat(header.length));
console.log(`semente ${seed} | família ${family} | comitê ${committee} | ${operators} honestos | ${rounds} rodadas`);
console.log(`critérios: alavancagem ≤ 1, Nakamoto ≥ 10, sobrevivência ≥ 80%`);
console.log("-".repeat(header.length));
console.log(header);
console.log("-".repeat(header.length));

for (const row of rows) {
  console.log(
    [
      pct(row.cap).padStart(6),
      fmt(row.cost, 4).padStart(9),
      pct(row.alpha).padStart(6),
      fmt(row.attackerLeverage, 2).padStart(7),
      String(row.attackerInstances).padStart(6),
      String(row.nakamoto === Infinity ? "∞" : row.nakamoto).padStart(9),
      pct(row.survival).padStart(8),
      (row.sustainable ? "sim" : "não").padStart(6),
    ].join("  "),
  );
}

console.log("-".repeat(header.length));

const sustainable = rows.filter((r) => r.sustainable);
console.log(`cenários que satisfazem todos os critérios: ${sustainable.length} de ${rows.length}`);

if (sustainable.length === 0) {
  console.log("\nRESULTADO: nenhum cenário sustentável.");
  console.log("Segundo a especificação, a Postura III falha na simulação e a decisão volta à mesa.");
} else {
  console.log("\nCenários sustentáveis:");
  for (const row of sustainable) {
    console.log(`  teto ${pct(row.cap)} | custo ${fmt(row.cost, 4)} | α ${pct(row.alpha)}`);
  }
  const best = sustainable.reduce((a, b) => (a.attackerLeverage <= b.attackerLeverage ? a : b));
  console.log(`\nMelhor por alavancagem: teto ${pct(best.cap)}, custo ${fmt(best.cost, 4)}`);
}

console.log("=".repeat(header.length));
console.log("Simulação não é prova de segurança. Nenhum parâmetro é decisão de protocolo.");
