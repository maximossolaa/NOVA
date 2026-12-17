//! Concentration and inclusion metrics for NOVA simulations.
//!
//! Every metric here is computed on *operators*, not on instances, because
//! the question is how much independent control exists. Where an instance
//! level figure is needed it is labelled as such.

/**
 * Smallest number of operators whose summed share reaches `threshold`.
 *
 * The threshold must be stated by the caller: "Nakamoto" without a
 * threshold is not a number. Returns `Infinity` when the shares never reach
 * the threshold (for example, an empty set).
 */
export function nakamoto(shares: number[], threshold = 1 / 3): number {
  if (!(threshold > 0 && threshold <= 1)) throw new Error("threshold must be in (0, 1]");
  const sorted = [...shares].sort((a, b) => b - a);
  let sum = 0;
  for (let i = 0; i < sorted.length; i++) {
    sum += sorted[i];
    if (sum >= threshold - 1e-12) return i + 1;
  }
  return Infinity;
}

/**
 * Herfindahl–Hirschman index: sum of squared shares.
 * Ranges from 1/n (perfectly even) to 1 (one holder).
 */
export function hhi(shares: number[]): number {
  return shares.reduce((acc, s) => acc + s * s, 0);
}

/**
 * Gini coefficient of a set of shares.
 * 0 = perfect equality, approaching 1 = one holder takes everything.
 */
export function gini(shares: number[]): number {
  if (shares.length === 0) return 0;
  const sorted = [...shares].sort((a, b) => a - b);
  const n = sorted.length;
  const total = sorted.reduce((a, b) => a + b, 0);
  if (total <= 0) return 0;
  let cumulative = 0;
  for (let i = 0; i < n; i++) cumulative += (i + 1) * sorted[i];
  return (2 * cumulative) / (n * total) - (n + 1) / n;
}

export interface OperatorEconomics {
  operator: number;
  stake: number;
  instances: number;
  /** Average share of the committee per round. */
  power: number;
  /** Consensus reward per round, in the same units as rewardPool. */
  revenue: number;
  /** Cost paid per round: instances × instanceCost + operational cost. */
  cost: number;
  profit: number;
}

export interface EconomicsOptions {
  /** Total consensus reward distributed per round. */
  rewardPool: number;
  /** Cost of running one instance per round. */
  instanceCost: number;
  /** Fixed cost of running an operator per round, whatever the instances. */
  operationalCost: number;
}

/**
 * Computes per-operator economics from observed power.
 *
 * Revenue is allocated by *power*, not by stake: an operator that cannot
 * convert stake into committee slots does not get paid for that stake.
 */
export function operatorEconomics(
  stakes: Map<number, number>,
  instanceCounts: Map<number, number>,
  power: Map<number, number>,
  options: EconomicsOptions,
): OperatorEconomics[] {
  const rows: OperatorEconomics[] = [];
  for (const [operator, stake] of stakes) {
    const instances = instanceCounts.get(operator) ?? 0;
    const share = power.get(operator) ?? 0;
    const revenue = share * options.rewardPool;
    const cost = instances * options.instanceCost + options.operationalCost;
    rows.push({
      operator,
      stake,
      instances,
      power: share,
      revenue,
      cost,
      profit: revenue - cost,
    });
  }
  return rows.sort((a, b) => a.operator - b.operator);
}

export interface InclusionOptions {
  /** An operator with profit below this is considered to have left. */
  breakEvenTolerance: number;
  /** Stake below this fraction of total stake counts as a small operator. */
  smallOperatorThreshold: number;
}

export interface InclusionReport {
  activeOperators: number;
  totalOperators: number;
  smallOperators: number;
  smallOperatorsActive: number;
  /** Fraction of small operators that stay profitable. */
  survivalRate: number;
  /** Smallest stake (as a fraction) that is profitable in this scenario. */
  entryFloor: number;
}

/**
 * Measures whether small operators survive the scenario.
 *
 * A scenario that fixes concentration by driving every small operator out is
 * a failure, not a success, so this is reported next to the concentration
 * metrics rather than after them.
 */
export function inclusionReport(
  rows: OperatorEconomics[],
  options: InclusionOptions,
): InclusionReport {
  const totalOperators = rows.length;
  const active = rows.filter((r) => r.profit >= -options.breakEvenTolerance);

  const small = rows.filter((r) => r.stake <= options.smallOperatorThreshold);
  const smallActive = small.filter((r) => r.profit >= -options.breakEvenTolerance);

  const profitable = rows.filter((r) => r.profit >= -options.breakEvenTolerance);
  const entryFloor =
    profitable.length === 0 ? Infinity : Math.min(...profitable.map((r) => r.stake));

  return {
    activeOperators: active.length,
    totalOperators,
    smallOperators: small.length,
    smallOperatorsActive: smallActive.length,
    survivalRate: small.length === 0 ? 1 : smallActive.length / small.length,
    entryFloor,
  };
}

/**
 * Power divided by stake share. The central number of the simulation:
 * above 1 means the operator holds more power than its capital implies.
 */
export function leverage(power: number, stake: number): number {
  if (stake <= 0) return 0;
  return power / stake;
}
