//! Identification regimes for the NOVA simulator (option 5).
//!
//! Option 5 proposes two regimes: an operator that declares its instances gets an
//! aggregate cap, and one that does not stays on the per-instance cap. This module
//! models what the protocol can actually *see*, which is the whole question:
//!
//! - An honest operator that declares is grouped correctly.
//! - An attacker may declare a false grouping, keep instances outside it, or
//!   create several groupings and pay the cost for each.
//!
//! Nothing here is a protocol rule. It is the smallest model that can tell whether
//! the regime does what it claims.

import type { Instance } from "./population.ts";

export interface DeclaredGroup {
  /** Operator the group belongs to, for measurement only. */
  operator: number;
  /** Instance indices the group claims. */
  members: number[];
  /** True when the group is a lie: it omits instances the operator really runs. */
  partial: boolean;
}

export interface RegimeOptions {
  /** Aggregate cap for a declared group, as a fraction of total stake. */
  aggregateCap: number;
  /** Per-instance cap for undeclared instances. */
  instanceCap: number;
  /** Stake bonded per declared group; lost when a lie is proven. */
  idCost: number;
  /** Probability that a partial declaration is proven, per round. */
  detectionProbability: number;
}

/**
 * Weight of one instance under the identification regimes.
 *
 * A declared instance is capped by the aggregate cap, which is then shared across
 * the group in proportion to stake. An undeclared instance is capped on its own.
 */
export function regimeWeights(
  instances: Instance[],
  declared: DeclaredGroup[],
  options: RegimeOptions,
): number[] {
  const weights = new Array(instances.length).fill(0);
  const inGroup = new Array(instances.length).fill(false);

  for (const group of declared) {
    let total = 0;
    for (const index of group.members) total += instances[index].stake;
    if (total <= 0) continue;
    // The group is capped as a whole, then the cap is spread by stake share.
    const groupWeight = Math.min(total, options.aggregateCap);
    for (const index of group.members) {
      weights[index] = (instances[index].stake / total) * groupWeight;
      inGroup[index] = true;
    }
  }

  for (let index = 0; index < instances.length; index++) {
    if (inGroup[index]) continue;
    weights[index] = Math.min(instances[index].stake, options.instanceCap);
  }

  return weights;
}

export interface RegimeEconomics {
  /** Stake bonded in declared groups. */
  bonded: number;
  /** Expected stake lost to proven lies this round. */
  expectedSlash: number;
  /** Number of declared groups. */
  groups: number;
}

/**
 * Expected cost of the declarations an operator made.
 *
 * A false grouping costs `idCost` per group only in expectation, because it is
 * only lost when proven. Modelling it as certain would flatter the design.
 */
export function regimeEconomics(
  declared: DeclaredGroup[],
  options: RegimeOptions,
): RegimeEconomics {
  const groups = declared.length;
  const bonded = groups * options.idCost;
  const lies = declared.filter((group) => group.partial).length;
  const expectedSlash = lies * options.idCost * options.detectionProbability;
  return { bonded, expectedSlash, groups };
}

/**
 * Builds the declarations an operator can make, given how many instances it really
 * controls and how many groupings it chooses to create.
 *
 * `groupings = 1` with `partial = false` is the honest operator. Anything else is
 * a strategy the attacker may try, and must be costed as such.
 */
export function declareGroups(
  operator: number,
  instanceIndices: number[],
  groupings: number,
  partial: boolean,
): DeclaredGroup[] {
  if (groupings <= 0 || instanceIndices.length === 0) return [];
  const perGroup = Math.ceil(instanceIndices.length / groupings);
  const groups: DeclaredGroup[] = [];

  for (let g = 0; g < groupings; g++) {
    const members = instanceIndices.slice(g * perGroup, (g + 1) * perGroup);
    if (members.length === 0) continue;
    // A partial declaration hides one instance from the protocol's view of the
    // group, so that instance is capped on its own instead.
    const declaredMembers = partial && members.length > 1 ? members.slice(0, -1) : members;
    groups.push({ operator, members: declaredMembers, partial });
  }

  return groups;
}
