//! Scenario runner for NOVA concentration simulations.
//!
//! A scenario fixes the population, the weighting family and the economic
//! parameters, then measures power, concentration, inclusion and the
//! attacker's best split strategy.

import { buildPopulation } from "./population.ts";
import type { Distribution, Population, SplitStrategy } from "./population.ts";
import { Rng } from "./rng.ts";
import { averagePower, accumulatePower, instanceWeights } from "./weighting.ts";
import type { WeightFamily, WeightOptions } from "./weighting.ts";
import {
  type InclusionOptions,
  type OperatorEconomics,
  gini,
  hhi,
  inclusionReport,
  leverage,
  nakamoto,
  operatorEconomics,
} from "./metrics.ts";

export interface ScenarioParams {
  seed: number;
  distribution: Distribution;
  operatorCount: number;
  attackerShare: number;
  /** Instances each honest operator runs. */
  honestInstances: number;
  /** Attacker instance counts to sweep. The best one is reported. */
  attackerInstanceSweep: number[];
  attackerShape: "equal" | "uneven";
  weightFamily: WeightFamily;
  /** Effective stake cap per instance, as a fraction of total stake. */
  cap: number;
  committeeSize: number;
  rounds: number;
  rewardPool: number;
  /** Cost of one instance per round, as a fraction of the reward pool. */
  instanceCost: number;
  operationalCost: number;
}

export interface ScenarioResult {
  params: ScenarioParams;
  /** Committee size actually used, after clamping to the eligible set. */
  effectiveCommitteeSize: number;
  eligibleInstances: number;
  /** Power share per operator, averaged over rounds. */
  powerByOperator: Map<number, number>;
  /** Attacker's best split, by power. */
  attackerBest: {
    instances: number;
    power: number;
    stake: number;
    leverage: number;
    profit: number;
  } | null;
  economics: OperatorEconomics[];
  concentration: {
    nakamotoThird: number;
    nakamotoHalf: number;
    hhi: number;
    giniStake: number;
    giniPower: number;
  };
  inclusion: ReturnType<typeof inclusionReport>;
  /** True when the attacker benefits from splitting. */
  splittingProfitable: boolean;
}

function stakeMap(population: Population): Map<number, number> {
  const map = new Map<number, number>();
  for (const operator of population.operators) map.set(operator.id, operator.stake);
  return map;
}

function instanceCountMap(population: Population): Map<number, number> {
  const map = new Map<number, number>();
  for (const instance of population.instances) {
    map.set(instance.operator, (map.get(instance.operator) ?? 0) + 1);
  }
  return map;
}

/**
 * Runs one scenario.
 *
 * The attacker's split is swept: each candidate split is simulated with the
 * same seed so the comparison is not polluted by draw noise, and the split
 * that gives the attacker the most power is reported.
 */
export function runScenario(params: ScenarioParams, inclusionOptions: InclusionOptions): ScenarioResult {
  if (params.attackerInstanceSweep.length === 0) {
    throw new Error("attackerInstanceSweep must not be empty");
  }

  const weightOptions: WeightOptions = { family: params.weightFamily, cap: params.cap };

  let bestAttacker: ScenarioResult["attackerBest"] = null;
  let bestPower = -Infinity;
  let bestEconomics: OperatorEconomics[] = [];
  let bestPowerMap = new Map<number, number>();
  let bestCommitteeSize = 0;
  let bestEligible = 0;

  for (const attackerInstances of params.attackerInstanceSweep) {
    const rng = new Rng(params.seed);
    const attackerSplit: SplitStrategy = { instances: attackerInstances, shape: params.attackerShape };

    const population = buildPopulation({
      rng,
      distribution: params.distribution,
      operatorCount: params.operatorCount,
      attackerShare: params.attackerShare,
      honestInstances: params.honestInstances,
      attackerSplit,
      softCap: params.cap === Infinity ? 0 : params.cap,
    });

    const weights = instanceWeights(population.instances, weightOptions);
    const effectiveCommitteeSize = Math.min(params.committeeSize, population.instances.length);

    // The committee draw must use the same stream for every candidate split,
    // so the seed is advanced past population construction deterministically.
    const drawRng = new Rng((params.seed ^ (attackerInstances * 0x9e3779b9)) >>> 0);
    const accumulator = accumulatePower(
      drawRng,
      population.instances,
      weights,
      effectiveCommitteeSize,
      params.rounds,
    );
    const power = averagePower(accumulator);

    const economics = operatorEconomics(stakeMap(population), instanceCountMap(population), power, {
      rewardPool: params.rewardPool,
      instanceCost: params.instanceCost,
      operationalCost: params.operationalCost,
    });

    const attackerRow = economics.find((row) => row.stake === params.attackerShare && params.attackerShare > 0);
    const attackerPower = attackerRow ? attackerRow.power : 0;

    if (attackerPower > bestPower) {
      bestPower = attackerPower;
      bestPowerMap = power;
      bestEconomics = economics;
      bestCommitteeSize = effectiveCommitteeSize;
      bestEligible = population.instances.length;
      if (attackerRow) {
        bestAttacker = {
          instances: attackerInstances,
          power: attackerRow.power,
          stake: attackerRow.stake,
          leverage: leverage(attackerRow.power, attackerRow.stake),
          profit: attackerRow.profit,
        };
      }
    }
  }

  const operatorShares: number[] = [];
  const powerShares: number[] = [];
  for (const row of bestEconomics) {
    operatorShares.push(row.stake);
    powerShares.push(row.power);
  }

  const splittingProfitable = (bestAttacker?.leverage ?? 0) > 1 + 1e-9;

  return {
    params,
    effectiveCommitteeSize: bestCommitteeSize,
    eligibleInstances: bestEligible,
    powerByOperator: bestPowerMap,
    attackerBest: bestAttacker,
    economics: bestEconomics,
    concentration: {
      nakamotoThird: nakamoto(powerShares, 1 / 3),
      nakamotoHalf: nakamoto(powerShares, 1 / 2),
      hhi: hhi(powerShares),
      giniStake: gini(operatorShares),
      giniPower: gini(powerShares),
    },
    inclusion: inclusionReport(bestEconomics, inclusionOptions),
    splittingProfitable,
  };
}
