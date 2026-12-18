//! Shared CLI argument parsing for the NOVA simulation tools.

import type { Distribution } from "./population.ts";
import type { WeightFamily } from "./weighting.ts";

export interface CommonArgs {
  seed: number;
  distribution: Distribution;
  operators: number;
  committee: number;
  rounds: number;
  attacker: number;
  cap: number;
  instanceCost: number;
  rewardPool: number;
  operationalCost: number;
  sweep: number[];
  shape: "equal" | "uneven";
  honestInstances: number;
}

const DISTRIBUTIONS: Distribution[] = ["uniform", "zipf", "pareto", "dominant"];
const FAMILIES: WeightFamily[] = ["linear", "capped", "cappedCost", "sqrt"];

export function parseCommon(argv: string[]): { args: CommonArgs; family: WeightFamily } {
  const args: CommonArgs = {
    seed: 20261217,
    distribution: "zipf",
    operators: 200,
    committee: 64,
    rounds: 5000,
    attacker: 0.33,
    cap: 0.01,
    instanceCost: 0.0005,
    rewardPool: 1,
    operationalCost: 0,
    sweep: [1, 2, 5, 10, 25, 50, 100],
    shape: "uneven",
    honestInstances: 1,
  };

  let family: WeightFamily = "cappedCost";

  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    const next = (): string => {
      const value = argv[++i];
      if (value === undefined) throw new Error(`missing value for ${flag}`);
      return value;
    };

    switch (flag) {
      case "--seed":
        args.seed = Number(next());
        break;
      case "--dist":
        args.distribution = parseDistribution(next());
        break;
      case "--operators":
        args.operators = Number(next());
        break;
      case "--committee":
        args.committee = Number(next());
        break;
      case "--rounds":
        args.rounds = Number(next());
        break;
      case "--attacker":
        args.attacker = Number(next());
        break;
      case "--cap":
        args.cap = Number(next());
        break;
      case "--instance-cost":
        args.instanceCost = Number(next());
        break;
      case "--reward-pool":
        args.rewardPool = Number(next());
        break;
      case "--operational-cost":
        args.operationalCost = Number(next());
        break;
      case "--sweep":
        args.sweep = next()
          .split(",")
          .map((v) => Number(v.trim()))
          .filter((v) => Number.isFinite(v) && v > 0);
        break;
      case "--shape":
        args.shape = next() === "equal" ? "equal" : "uneven";
        break;
      case "--honest-instances":
        args.honestInstances = Number(next());
        break;
      case "--family":
        family = parseFamily(next());
        break;
      default:
        throw new Error(`unknown argument: ${flag}`);
    }
  }

  validate(args);
  return { args, family };
}

export function parseDistribution(value: string): Distribution {
  if (!DISTRIBUTIONS.includes(value as Distribution)) {
    throw new Error(`unknown distribution "${value}"; expected one of ${DISTRIBUTIONS.join(", ")}`);
  }
  return value as Distribution;
}

export function parseFamily(value: string): WeightFamily {
  if (!FAMILIES.includes(value as WeightFamily)) {
    throw new Error(`unknown weight family "${value}"; expected one of ${FAMILIES.join(", ")}`);
  }
  return value as WeightFamily;
}

export function validate(args: CommonArgs): void {
  const positive = (name: string, value: number): void => {
    if (!Number.isFinite(value) || value <= 0) throw new Error(`${name} must be a positive number`);
  };
  positive("--operators", args.operators);
  positive("--committee", args.committee);
  positive("--rounds", args.rounds);
  positive("--cap", args.cap);
  positive("--reward-pool", args.rewardPool);

  if (args.attacker < 0 || args.attacker >= 1) {
    throw new Error("--attacker must be in [0, 1)");
  }
  if (args.instanceCost < 0) throw new Error("--instance-cost must be >= 0");
  if (args.operationalCost < 0) throw new Error("--operational-cost must be >= 0");
  if (args.sweep.length === 0) throw new Error("--sweep must contain at least one instance count");
}

/** Formats a number with fixed decimals, using pt-BR style decimal comma. */
export function fmt(value: number, decimals = 4): string {
  if (!Number.isFinite(value)) return "∞";
  return value.toFixed(decimals).replace(".", ",");
}

/** Formats a fraction as a percentage with one decimal. */
export function pct(value: number): string {
  if (!Number.isFinite(value)) return "∞";
  return `${(value * 100).toFixed(1).replace(".", ",")}%`;
}
