//! Stake distributions and operator construction for NOVA simulations.
//!
//! Everything is expressed as a fraction of total stake, so scenarios are
//! comparable regardless of the absolute supply.

import { Rng } from "./rng.ts";

export type Distribution = "uniform" | "zipf" | "pareto" | "dominant";

export interface Instance {
  /** Stake held by this instance, as a fraction of total stake. */
  stake: number;
  /** Operator that controls this instance. */
  operator: number;
}

export interface Operator {
  id: number;
  /** Stake held by the operator before any splitting, as a fraction. */
  stake: number;
  /** True when the operator is the modelled attacker. */
  attacker: boolean;
}

export interface Population {
  operators: Operator[];
  /** Instances exactly as the operator chose to split them. */
  instances: Instance[];
}

/** Normalises an array of positive weights to sum to 1. */
export function normalise(values: number[]): number[] {
  const total = values.reduce((a, b) => a + b, 0);
  if (!(total > 0)) throw new Error("normalise: total must be positive");
  return values.map((v) => v / total);
}

/**
 * Draws `n` operator stakes from a distribution and normalises them to
 * sum to 1. The attacker, when present, is inserted afterwards by the
 * caller so that its share is exact rather than drawn.
 */
export function drawStakes(rng: Rng, distribution: Distribution, n: number): number[] {
  const raw: number[] = [];

  switch (distribution) {
    case "uniform": {
      for (let i = 0; i < n; i++) raw.push(1);
      break;
    }
    case "zipf": {
      // Classic Zipf with s = 1: rank i has weight 1/i.
      for (let i = 1; i <= n; i++) raw.push(1 / i);
      break;
    }
    case "pareto": {
      // Pareto(alpha = 1.5) sampled by inverse transform.
      const alpha = 1.5;
      const xm = 1;
      for (let i = 0; i < n; i++) {
        const u = 1 - rng.nextFloat();
        raw.push(xm / Math.pow(u, 1 / alpha));
      }
      break;
    }
    case "dominant": {
      // One large holder plus a long tail of small holders.
      raw.push(n);
      for (let i = 0; i < n; i++) raw.push(1);
      break;
    }
    default: {
      const exhaustive: never = distribution;
      throw new Error(`unknown distribution: ${exhaustive}`);
    }
  }

  return normalise(raw);
}

export interface SplitStrategy {
  /** Number of instances the operator creates. */
  instances: number;
  /** "equal" divides evenly; "uneven" makes each instance below the cap unevenly. */
  shape: "equal" | "uneven";
}

/**
 * Splits an operator's stake into instances.
 *
 * `uneven` models an operator that wants each instance to sit just below a
 * cap: the split is random but every instance stays under `softCap` when
 * possible. When the stake is too small to fill that many instances, fewer
 * instances are produced.
 */
export function splitStake(
  rng: Rng,
  stake: number,
  strategy: SplitStrategy,
  softCap: number,
): number[] {
  const n = Math.max(1, Math.floor(strategy.instances));
  if (n === 1) return [stake];

  if (strategy.shape === "equal") {
    const each = stake / n;
    return new Array(n).fill(each);
  }

  // Uneven: draw n random weights, then scale so the total is the stake,
  // but never exceed the soft cap if it is reachable.
  const weights = [];
  for (let i = 0; i < n; i++) weights.push(0.5 + rng.nextFloat());
  const normalised = normalise(weights);
  const parts = normalised.map((w) => w * stake);

  if (softCap > 0) {
    // Rescale any part above the cap into the others.
    let excess = 0;
    for (let i = 0; i < parts.length; i++) {
      if (parts[i] > softCap) {
        excess += parts[i] - softCap;
        parts[i] = softCap;
      }
    }
    for (let pass = 0; pass < 4 && excess > 0; pass++) {
      const room = parts.map((p) => Math.max(0, softCap - p));
      const totalRoom = room.reduce((a, b) => a + b, 0);
      if (totalRoom <= 0) break;
      const moved = Math.min(excess, totalRoom);
      for (let i = 0; i < parts.length; i++) parts[i] += (room[i] / totalRoom) * moved;
      excess -= moved;
    }
    // Anything still over the cap (stake simply too large) stays where it is.
  }

  return parts;
}

export interface PopulationOptions {
  rng: Rng;
  distribution: Distribution;
  /** Number of honest operators, before the attacker is added. */
  operatorCount: number;
  /** Attacker's share of total stake, as a fraction. 0 means no attacker. */
  attackerShare: number;
  /** Instances per honest operator. */
  honestInstances: number;
  /** Attacker's split strategy. */
  attackerSplit: SplitStrategy;
  /** Cap used only to shape the uneven split. */
  softCap: number;
}

/**
 * Builds a population whose stakes sum to 1.
 *
 * The attacker takes `attackerShare`; the honest operators share the rest
 * according to `distribution`.
 */
export function buildPopulation(options: PopulationOptions): Population {
  const { rng, distribution, operatorCount, attackerShare, honestInstances, attackerSplit, softCap } =
    options;

  if (attackerShare < 0 || attackerShare >= 1) {
    throw new Error("attackerShare must be in [0, 1)");
  }

  const honestTotal = 1 - attackerShare;
  const honestShares = drawStakes(rng, distribution, operatorCount);

  const operators: Operator[] = [];
  const instances: Instance[] = [];

  for (let i = 0; i < operatorCount; i++) {
    const stake = honestShares[i] * honestTotal;
    operators.push({ id: i, stake, attacker: false });
    const parts = splitStake(rng, stake, { instances: honestInstances, shape: "equal" }, softCap);
    for (const part of parts) instances.push({ stake: part, operator: i });
  }

  if (attackerShare > 0) {
    const attackerId = operators.length;
    operators.push({ id: attackerId, stake: attackerShare, attacker: true });
    const parts = splitStake(rng, attackerShare, attackerSplit, softCap);
    for (const part of parts) instances.push({ stake: part, operator: attackerId });
  }

  return { operators, instances };
}
