//! Tests for the NOVA concentration simulator.
//!
//! These check that the simulation *measures what it claims to measure*.
//! A simulator with a broken draw silently produces confident nonsense, so
//! the properties below are asserted directly rather than trusted.
//!
//! Run: node --experimental-strip-types --test sim/tests/

import assert from "node:assert/strict";
import { test } from "node:test";

import { Rng } from "../src/rng.ts";
import { drawStakes, normalise, splitStake } from "../src/population.ts";
import { drawCommittee, instanceWeights } from "../src/weighting.ts";
import { gini, hhi, nakamoto } from "../src/metrics.ts";

test("Rng is deterministic for the same seed", () => {
  const a = new Rng(12345);
  const b = new Rng(12345);
  for (let i = 0; i < 100; i++) assert.equal(a.nextUint32(), b.nextUint32());
});

test("Rng produces values in [0, 1)", () => {
  const rng = new Rng(7);
  for (let i = 0; i < 10000; i++) {
    const value = rng.nextFloat();
    assert.ok(value >= 0 && value < 1, `out of range: ${value}`);
  }
});

test("Rng is roughly uniform", () => {
  const rng = new Rng(99);
  const buckets = new Array(10).fill(0);
  const n = 100000;
  for (let i = 0; i < n; i++) buckets[Math.floor(rng.nextFloat() * 10)]++;
  const expected = n / 10;
  for (const count of buckets) {
    assert.ok(Math.abs(count - expected) / expected < 0.05, `bucket ${count} too far from ${expected}`);
  }
});

test("drawStakes normalises to 1 for every distribution", () => {
  for (const distribution of ["uniform", "zipf", "pareto", "dominant"] as const) {
    const stakes = drawStakes(new Rng(1), distribution, 100);
    const total = stakes.reduce((a, b) => a + b, 0);
    assert.ok(Math.abs(total - 1) < 1e-9, `${distribution} sums to ${total}`);
    assert.ok(stakes.every((s) => s > 0), `${distribution} produced a non-positive stake`);
  }
});

test("normalise rejects a zero total", () => {
  assert.throws(() => normalise([0, 0, 0]));
});

test("splitStake preserves the total stake", () => {
  for (const instances of [1, 2, 5, 10, 100]) {
    const parts = splitStake(new Rng(3), 0.33, { instances, shape: "equal" }, 0.01);
    assert.equal(parts.length, instances);
    const total = parts.reduce((a, b) => a + b, 0);
    assert.ok(Math.abs(total - 0.33) < 1e-9, `${instances} parts sum to ${total}`);
  }
});

test("splitStake uneven respects the soft cap when the stake allows it", () => {
  const parts = splitStake(new Rng(4), 0.05, { instances: 20, shape: "uneven" }, 0.01);
  assert.ok(parts.every((p) => p <= 0.01 + 1e-9), "a part exceeded the soft cap");
  const total = parts.reduce((a, b) => a + b, 0);
  assert.ok(Math.abs(total - 0.05) < 1e-9);
});

test("instanceWeight applies the cap and the square root as specified", () => {
  assert.equal(instanceWeights([{ stake: 0.5, operator: 0 }], { family: "linear", cap: 0.01 })[0], 0.5);
  assert.equal(instanceWeights([{ stake: 0.5, operator: 0 }], { family: "capped", cap: 0.01 })[0], 0.01);
  assert.ok(
    Math.abs(
      instanceWeights([{ stake: 0.25, operator: 0 }], { family: "sqrt", cap: 0.01 })[0] - 0.5,
    ) < 1e-12,
  );
});

test("drawCommittee gives each slot an independent weighted draw", () => {
  // One heavy instance and many light ones. With replacement, the heavy one
  // must appear in a large share of slots; without replacement it could
  // appear at most once per committee.
  const weights = [0.5, ...new Array(100).fill(0.005)];
  const rng = new Rng(11);
  let heavySlots = 0;
  const rounds = 500;
  const committeeSize = 64;
  for (let round = 0; round < rounds; round++) {
    const committee = drawCommittee(rng, weights, committeeSize);
    assert.equal(committee.length, committeeSize);
    heavySlots += committee.filter((index) => index === 0).length;
  }
  const share = heavySlots / (rounds * committeeSize);
  // 0.5 / (0.5 + 0.5) = 0.5 of the weight.
  assert.ok(Math.abs(share - 0.5) < 0.03, `heavy instance got ${share.toFixed(3)} of slots, expected ~0.5`);
});

test("drawCommittee is unbiased between two equal-weight groups", () => {
  const weights = [...new Array(100).fill(0.0033), ...new Array(200).fill(0.00335)];
  const rng = new Rng(20261217);
  let groupA = 0;
  let total = 0;
  for (let round = 0; round < 1000; round++) {
    for (const index of drawCommittee(rng, weights, 64)) {
      total++;
      if (index < 100) groupA++;
    }
  }
  const share = groupA / total;
  assert.ok(Math.abs(share - 0.33) < 0.01, `group A got ${share.toFixed(4)}, expected ~0.33`);
});

test("drawCommittee never returns an empty slot when weight exists", () => {
  const weights = [0.5, 0.5];
  const committee = drawCommittee(new Rng(1), weights, 10);
  assert.equal(committee.length, 10);
  assert.ok(committee.every((i) => i === 0 || i === 1));
});

test("nakamoto needs a stated threshold and counts the smallest set", () => {
  assert.equal(nakamoto([0.4, 0.3, 0.2, 0.1], 1 / 3), 1);
  assert.equal(nakamoto([0.2, 0.2, 0.2, 0.2, 0.2], 1 / 3), 2);
  assert.equal(nakamoto([0.1, 0.1], 1 / 3), Infinity);
  assert.throws(() => nakamoto([0.5], 0));
  assert.throws(() => nakamoto([0.5], 1.5));
});

test("hhi and gini reach their extremes", () => {
  assert.ok(Math.abs(hhi([0.5, 0.5]) - 0.5) < 1e-12);
  assert.ok(Math.abs(hhi([1]) - 1) < 1e-12);
  assert.ok(Math.abs(gini([1, 1, 1, 1])) < 1e-12);
  assert.ok(gini([0, 0, 0, 1]) > 0.7);
});
