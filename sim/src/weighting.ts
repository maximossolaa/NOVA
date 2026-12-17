//! Weighting families and committee selection for NOVA simulations.
//!
//! These implement the four families specified in
//! `docs/SIMULADOR-CONCENTRACAO-ESPECIFICACAO.md` section 3.
//!
//! None of these is an approved protocol rule. They exist to be compared.

import type { Instance } from "./population.ts";
import { Rng } from "./rng.ts";

export type WeightFamily = "linear" | "capped" | "cappedCost" | "sqrt";

export interface WeightOptions {
  family: WeightFamily;
  /**
   * Effective stake cap per instance, as a fraction of total stake.
   * `Infinity` means no cap. Used by "capped" and "cappedCost".
   */
  cap: number;
}

/**
 * Weight of one instance before any cost is applied.
 *
 * The instance cost is *not* part of the weight: it is an economic cost the
 * operator pays per instance, handled by the economics module. Keeping the
 * two separate makes it obvious that a cost cannot buy power back.
 */
export function instanceWeight(stake: number, options: WeightOptions): number {
  switch (options.family) {
    case "linear":
      return stake;
    case "capped":
    case "cappedCost":
      return Math.min(stake, options.cap);
    case "sqrt":
      return Math.sqrt(stake);
    default: {
      const exhaustive: never = options.family;
      throw new Error(`unknown weight family: ${exhaustive}`);
    }
  }
}

export function instanceWeights(instances: Instance[], options: WeightOptions): number[] {
  return instances.map((instance) => instanceWeight(instance.stake, options));
}

/**
 * Draws one committee of size `k`, each slot an independent weighted draw.
 *
 * Sampling is *with replacement*: every slot is a fresh draw over all
 * instances. This is the model that lets a single instance holding a large
 * stake take many slots, which is what proportional power means.
 *
 * An earlier version drew without replacement (setting a chosen instance's
 * weight to zero). That silently capped any single instance at one slot per
 * committee and made fragmenting into many instances the only way to gain
 * power — an artefact of the algorithm, not a property of the protocol. The
 * defect was found while reviewing the first sweep results.
 */
export function drawCommittee(rng: Rng, weights: number[], k: number): number[] {
  const picked: number[] = [];
  for (let slot = 0; slot < k; slot++) {
    picked.push(rng.pickWeighted(weights));
  }
  return picked;
}

export interface PowerAccumulator {
  /** Sum of per-round operator shares of the committee. */
  perOperator: Map<number, number>;
  rounds: number;
}

export function newAccumulator(): PowerAccumulator {
  return { perOperator: new Map(), rounds: 0 };
}

/**
 * Runs `rounds` committee draws and accumulates each operator's average
 * share of the committee.
 *
 * Cost: O(rounds × k × instances). Kept deliberately simple; correctness
 * matters more than speed at this size.
 */
export function accumulatePower(
  rng: Rng,
  instances: Instance[],
  weights: number[],
  committeeSize: number,
  rounds: number,
  accumulator: PowerAccumulator = newAccumulator(),
): PowerAccumulator {
  if (committeeSize <= 0) throw new Error("committeeSize must be positive");

  for (let round = 0; round < rounds; round++) {
    const committee = drawCommittee(rng, weights, committeeSize);
    for (const index of committee) {
      const operator = instances[index].operator;
      accumulator.perOperator.set(
        operator,
        (accumulator.perOperator.get(operator) ?? 0) + 1 / committee.length,
      );
    }
    accumulator.rounds++;
  }

  return accumulator;
}

/** Converts accumulated totals into averages per round. */
export function averagePower(accumulator: PowerAccumulator): Map<number, number> {
  const result = new Map<number, number>();
  if (accumulator.rounds === 0) return result;
  for (const [operator, total] of accumulator.perOperator) {
    result.set(operator, total / accumulator.rounds);
  }
  return result;
}
