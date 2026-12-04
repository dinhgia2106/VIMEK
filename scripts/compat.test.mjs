// Independent contract tests for the browser compatibility checker and website build.
// Run with: node --test --test-isolation=none scripts/compat.test.mjs scripts/build-site.test.mjs

import { test, describe, before, after } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm, readFile, stat } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";
import { performance } from "node:perf_hooks";
import { buildSite } from "./build-site.mjs";

const rootDir = fileURLToPath(new URL("..", import.meta.url));
const coreSource = await readFile(new URL("../site/compat-core.js", import.meta.url), "utf8");
const workerSource = await readFile(new URL("../site/compat-worker.js", import.meta.url), "utf8");
const uiSource = await readFile(new URL("../site/compat-ui.js", import.meta.url), "utf8");
const coreContext = vm.createContext({});
vm.runInContext(coreSource, coreContext, { filename: "compat-core.js" });
const compat = coreContext.VimekCompat;

function windowsProbe(overrides = {}) {
  return {
    userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
    hardwareConcurrency: 8,
    deviceMemory: 8,
    hasWorker: true,
    hasWebAssembly: true,
    hasWasmSimd: true,
    ...overrides,
  };
}

function macProbe(overrides = {}) {
  return {
    userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)",
    platform: "MacIntel",
    hardwareConcurrency: 8,
    ...overrides,
  };
}

function metrics(overrides = {}) {
  return {
    workerMode: "workers",
    workerCount: 4,
    burstCount: 5,
    parallelBurstMs: 35,
    parallelP95Ms: 40,
    singleThreadBurstMs: 120,
    baselineFrameMs: 16.7,
    loadedP95FrameMs: 18,
    droppedFrameRate: 0.01,
    ...overrides,
  };
}

function assertFiniteNumbers(value, location = "result") {
  if (typeof value === "number") {
    assert.ok(Number.isFinite(value), `${location} must be finite; received ${value}`);
  } else if (value && typeof value === "object") {
    for (const [key, child] of Object.entries(value)) {
      assertFiniteNumbers(child, `${location}.${key}`);
    }
  }
}

describe("environment detection", () => {
  for (const [version, expected] of [
    ["13.0.0", "11"], ["19.0.0", "11"],
    ["1.0.0", "10"], ["12.0.0", "10"],
    ["0.1.0", "7"], ["0.2.0", "8"], ["0.3.0", "8.1"],
  ]) {
    test(`Windows UA-CH ${version} identifies Windows ${expected}`, () => {
      const env = compat.detectEnvironment(windowsProbe({
        userAgentData: { platform: "Windows", platformVersion: version, architecture: "x86", bitness: "64" },
      }));
      assert.equal(env.osFamily, "windows");
      assert.equal(env.osVersionCode, expected);
      assert.equal(env.arch, "x64");
      assert.equal(env.autoRunBenchmark, !["7", "8", "8.1"].includes(expected));
    });
  }

  for (const [nt, version] of [["10.0", "10-11"], ["6.1", "7"], ["6.2", "8"], ["6.3", "8.1"]]) {
    test(`Windows NT ${nt} is detected without UA-CH`, () => {
      const env = compat.detectEnvironment(windowsProbe({ userAgent: `Windows NT ${nt}; Win64; x64` }));
      assert.equal(env.osFamily, "windows");
      assert.equal(env.osVersionCode, version);
      assert.equal(env.arch, "x64");
      assert.equal(env.autoRunBenchmark, version === "10-11");
    });
  }

  const windowsArchitectures = [
    { name: "64-bit UA-CH", hints: { architecture: "x86", bitness: "64" }, arch: "x64" },
    { name: "32-bit UA-CH", hints: { architecture: "x86", bitness: "32" }, arch: "x86" },
    { name: "ARM64 UA-CH", hints: { architecture: "arm", bitness: "64" }, arch: "arm64" },
    { name: "WOW64 with 32-bit browser", hints: { architecture: "x86", bitness: "32", wow64: true }, arch: "x64" },
    { name: "WOW64 without bitness", hints: { architecture: "x86", wow64: true }, arch: "x64" },
    { name: "masked architecture", hints: {}, arch: "unknown" },
    { name: "Win32 UA", ua: "Windows NT 10.0; Win32", arch: "x86" },
    { name: "WOW64 UA", ua: "Windows NT 10.0; WOW64", arch: "x64" },
    { name: "ARM64 UA", ua: "Windows NT 10.0; ARM64", arch: "arm64" },
  ];
  for (const fixture of windowsArchitectures) {
    test(`Windows architecture: ${fixture.name}`, () => {
      const env = compat.detectEnvironment(windowsProbe({
        userAgent: fixture.ua || "Windows NT 10.0",
        userAgentData: fixture.hints && { platform: "Windows", platformVersion: "13.0", ...fixture.hints },
      }));
      assert.equal(env.arch, fixture.arch);
      assert.equal(env.autoRunBenchmark, fixture.arch !== "x86");
      assert.equal(env.isMobile, false);
    });
  }

  for (const [name, probe, arch] of [
    ["Apple Silicon UA-CH", { userAgentData: { platform: "macOS", platformVersion: "14.0", architecture: "arm", bitness: "64" } }, "arm64"],
    ["Intel UA-CH", { userAgentData: { platform: "macOS", architecture: "x86", bitness: "64" } }, "x64"],
    ["explicit Apple Silicon GPU", { gpuRenderer: "ANGLE (Apple, Apple M2, Metal)" }, "arm64"],
    ["Intel GPU", { gpuRenderer: "Intel Iris Plus Graphics" }, "x64"],
    ["AMD GPU", { gpuRenderer: "AMD Radeon Pro 5500M" }, "x64"],
    ["masked Safari", { gpuRenderer: "Apple" }, "unknown"],
    ["ambiguous Safari Apple GPU", { gpuRenderer: "Apple GPU" }, "unknown"],
    ["masked Firefox", {}, "unknown"],
  ]) {
    test(`macOS architecture: ${name}`, () => {
      const env = compat.detectEnvironment(macProbe(probe));
      assert.equal(env.osFamily, "macos");
      assert.equal(env.arch, arch);
      assert.equal(env.platformSupport, arch === "arm64" ? "macos_arm64" : arch === "x64" ? "macos_x64" : "macos_unknown_arch");
      assert.equal(env.isMobile, false);
      assert.equal(env.autoRunBenchmark, arch !== "x64");
      assert.equal(env.osVersionCode, probe.userAgentData?.platformVersion ? "14" : null);
    });
  }

  for (const version of ["12.5.0", "13.6.0"]) {
    for (const [architecture, expectedArch] of [["arm", "arm64"], ["x86", "x64"], [undefined, "unknown"]]) {
      const expectedSupport = expectedArch === "x64" ? "macos_x64" : "macos_legacy";
      test(`macOS ${version} on ${expectedArch} classifies as ${expectedSupport} (typing only)`, () => {
        const env = compat.detectEnvironment(macProbe({
          userAgentData: { platform: "macOS", platformVersion: version, architecture, bitness: "64" },
        }));
        assert.equal(env.osFamily, "macos");
        assert.equal(env.arch, expectedArch);
        assert.equal(env.osVersionCode, version.split(".")[0]);
        assert.equal(env.platformSupport, expectedSupport);
        assert.equal(env.canRunAiOnPlatform, false);
        assert.equal(env.autoRunBenchmark, false);
        for (const result of [compat.evaluateEnvironmentOnly(env), compat.evaluateBenchmark(env, metrics())]) {
          assert.equal(result.overallStatus, "typing_only");
          assert.equal(result.recommendation, "macos_source");
        }
      });
    }
  }

  for (const [name, probe, osFamily, isMobile] of [
    ["Android UA", { userAgent: "Mozilla/5.0 (Linux; Android 15; arm64)" }, "android", true],
    ["Android UA-CH", { userAgentData: { platform: "Android", mobile: true } }, "android", true],
    ["iPhone", { userAgent: "iPhone; CPU iPhone OS 18_0 like Mac OS X" }, "ios", true],
    ["iPad", { userAgent: "iPad; CPU OS 18_0 like Mac OS X" }, "ios", true],
    ["iPadOS desktop UA", macProbe({ maxTouchPoints: 5 }), "ios", true],
    ["iPadOS platform only", { platform: "MacIntel", maxTouchPoints: 2 }, "ios", true],
    ["Linux", { userAgent: "Mozilla/5.0 (X11; Linux x86_64)" }, "linux", false],
    ["ChromeOS", { userAgent: "Mozilla/5.0 (X11; CrOS x86_64 16000.0.0)" }, "chromeos", false],
    ["empty probe", {}, "unknown", false],
    ["missing probe", undefined, "unknown", false],
    ["null probe", null, "unknown", false],
  ]) {
    test(`unsupported environment: ${name}`, () => {
      const env = compat.detectEnvironment(probe);
      assert.equal(env.osFamily, osFamily);
      assert.equal(env.isMobile, isMobile);
      assert.equal(env.canRunAiOnPlatform, false);
      assert.equal(env.autoRunBenchmark, false);
    });
  }

  for (const [cores, expectedCores, workers] of [
    [undefined, null, 2], [0, null, 2], [-4, null, 2], [NaN, null, 2],
    [Infinity, null, 2], [1, 1, 1], [2, 2, 2], [3, 3, 3], [4, 4, 4], [64, 64, 4],
  ]) {
    test(`hardware concurrency ${String(cores)} is normalized and workers are capped`, () => {
      const env = compat.detectEnvironment(windowsProbe({ hardwareConcurrency: cores }));
      assert.equal(env.cores, expectedCores);
      assert.equal(env.recommendedWorkerCount, workers);
      assert.ok(env.recommendedWorkerCount >= 1 && env.recommendedWorkerCount <= 4);
    });
  }

  for (const [memory, expected, capped] of [
    [undefined, null, false], [null, null, false], [0, null, false], [-1, null, false],
    [NaN, null, false], [2, 2, false], [4, 4, false], [8, 8, true], [16, 16, false],
  ]) {
    test(`device memory ${String(memory)} preserves browser privacy limits`, () => {
      const env = compat.detectEnvironment(windowsProbe({ deviceMemory: memory }));
      assert.equal(env.ramGb, expected);
      assert.equal(env.ramCapped, capped);
    });
  }
});

describe("workload kernel", () => {
  for (const total of [0, 1, 2, 7, 64, 67]) {
    for (const workers of [1, 2, 3, 4]) {
      test(`splits ${total} units across ${workers} workers without loss`, () => {
        const plan = Array.from(compat.splitUnitsAcrossWorkers(total, workers));
        assert.equal(plan.length, workers);
        assert.equal(plan.reduce((sum, units) => sum + units, 0), total);
        assert.ok(plan.every((units) => Number.isInteger(units) && units >= 0));
        assert.ok(Math.max(...plan) - Math.min(...plan) <= 1);
      });
    }
  }

  for (const invalid of [undefined, null, 0, -1, NaN, "invalid", Infinity]) {
    test(`invalid worker count ${String(invalid)} safely preserves work`, () => {
      // Isolate invalid counts so an unbounded production loop cannot hang the test runner.
      const context = vm.createContext({ invalid });
      vm.runInContext(coreSource, context);
      let plan;
      assert.doesNotThrow(() => {
        plan = vm.runInContext("VimekCompat.splitUnitsAcrossWorkers(7, invalid)", context, { timeout: 100 });
      }, "invalid worker counts must finish safely");
      assert.ok(plan.length >= 1, "a safe fallback must allocate at least one worker");
      assert.equal(Array.from(plan).reduce((sum, units) => sum + units, 0), 7);
      assert.ok(Array.from(plan).every((units) => Number.isInteger(units) && units >= 0));
    });
  }

  test("kernel buffers and checksums are non-trivial, deterministic, and input-sensitive", () => {
    const first = compat.createKernelState(3);
    const second = compat.createKernelState(3);
    assert.notEqual(first.weights, second.weights);
    for (const key of ["weights", "activations", "crfTransitions", "crfEmissions"]) {
      const buffer = first[key];
      assert.ok(ArrayBuffer.isView(buffer), `${key} must be a typed buffer`);
      assert.ok(buffer.length > 1);
      assert.ok(new Set(buffer.subarray(0, 1024)).size > 1, `${key} must contain varied data`);
    }
    const checksum = compat.runWorkloadUnits(first, 2, 2);
    assert.ok(Number.isFinite(checksum));
    assert.notEqual(checksum, 0);
    assert.equal(compat.runWorkloadUnits(second, 2, 2), checksum);
    assert.equal(compat.runWorkloadUnits(first, 2, 2), checksum, "reusing a state must be deterministic");
    assert.notEqual(compat.runWorkloadUnits(compat.createKernelState(4), 2, 2), checksum);
    assert.notEqual(compat.runWorkloadUnits(compat.createKernelState(3), 3, 2), checksum);
    assert.ok(Array.from(first.hidden).some((value) => value !== 0));
    assert.ok(Array.from(first.attentionScores).some((value) => value !== 0));
    assertFiniteNumbers(Array.from(first.hidden));
  });

  test("SIMD detection returns a boolean, including unavailable or throwing WebAssembly", () => {
    assert.equal(typeof compat.detectWasmSimd(), "boolean");
    for (const WebAssembly of [undefined, {}, { validate() { throw new Error("blocked"); } }]) {
      const context = vm.createContext({ WebAssembly });
      vm.runInContext(coreSource, context);
      assert.equal(context.VimekCompat.detectWasmSimd(), false);
    }
  });
});

function workerSandbox() {
  const messages = [];
  const listeners = new Map();
  const context = vm.createContext({ performance });
  context.self = context;
  context.postMessage = (message) => messages.push(message);
  context.addEventListener = (type, listener) => listeners.set(type, listener);
  context.importScripts = (url) => {
    assert.equal(url, "./compat-core.js");
    vm.runInContext(coreSource, context, { filename: "compat-core.js" });
  };
  vm.runInContext(workerSource, context, { filename: "compat-worker.js" });
  assert.equal(typeof listeners.get("message"), "function");
  return { context, messages, send: (data) => listeners.get("message")({ data }) };
}

describe("worker message protocol", () => {
  test("init acknowledges identity and run returns timed deterministic work", () => {
    const worker = workerSandbox();
    worker.send({ type: "init", id: "init-1", workerId: 2 });
    assert.equal(worker.messages.length, 1);
    const ready = worker.messages[0];
    assert.equal(ready.type, "ready");
    assert.equal(ready.id, "init-1");
    assert.equal(ready.workerId, 2);
    assert.ok(Number.isFinite(ready.initMs) && ready.initMs >= 0);
    const expected = compat.runWorkloadUnits(compat.createKernelState(2), 3, 2);
    for (const id of ["run-1", "run-2"]) {
      worker.send({ type: "run", id, workerId: 2, startUnit: 3, units: 2 });
      const done = worker.messages.at(-1);
      assert.equal(done.type, "done");
      assert.equal(done.id, id);
      assert.equal(done.workerId, 2);
      assert.ok(Number.isFinite(done.elapsedMs) && done.elapsedMs >= 0);
      assert.equal(done.checksum, expected);
    }
    assert.equal(worker.messages.length, 3);
  });

  test("run supports lazy initialization and worker zero", () => {
    const worker = workerSandbox();
    worker.send({ type: "run", id: 0, workerId: 0, startUnit: 0, units: 1 });
    assert.equal(worker.messages.length, 1);
    assert.equal(worker.messages[0].type, "done");
    assert.equal(worker.messages[0].id, 0);
    assert.equal(worker.messages[0].workerId, 0);
    assert.equal(worker.messages[0].checksum, compat.runWorkloadUnits(compat.createKernelState(0), 0, 1));
  });

  for (const phase of ["init", "run"]) {
    test(`${phase} failures return correlated error messages`, () => {
      const worker = workerSandbox();
      const method = phase === "init" ? "createKernelState" : "runWorkloadUnits";
      worker.context.VimekCompat[method] = () => { throw new Error("synthetic kernel failure"); };
      assert.doesNotThrow(() => worker.send({ type: phase, id: "failed", workerId: 3, units: 1 }));
      assert.equal(worker.messages.length, 1);
      assert.equal(worker.messages[0].type, "error");
      assert.equal(worker.messages[0].id, "failed");
      assert.equal(worker.messages[0].workerId, 3);
      assert.match(worker.messages[0].message, /synthetic kernel failure/);
    });
  }

  test("unrecognized and non-object messages are ignored", () => {
    const worker = workerSandbox();
    for (const message of [null, undefined, "run", 4, {}, { type: "unknown" }]) {
      assert.doesNotThrow(() => worker.send(message));
    }
    assert.equal(worker.messages.length, 0);
  });
});

describe("benchmark evaluation", () => {
  test("calibration uses the relaxed typing cadence", () => {
    assert.equal(compat.TYPING_BURST_INTERVAL_MS, 450);
  });

  for (const [name, probe, latency, p95] of [
    ["native SIMD", windowsProbe(), 71, 136],
    ["without SIMD", windowsProbe({ hasWasmSimd: false }), 84, 162],
    ["Windows ARM64", windowsProbe({ userAgent: "Windows NT 10.0; ARM64" }), 101, 196],
    ["Windows ARM64 without SIMD", windowsProbe({ userAgent: "Windows NT 10.0; ARM64", hasWasmSimd: false }), 101, 196],
  ]) {
    test(`${name} applies the specified latency calibration and overhead`, () => {
      const result = compat.evaluateBenchmark(compat.detectEnvironment(probe), metrics({ parallelBurstMs: 100, parallelP95Ms: 200 }));
      assert.equal(result.estimatedLatencyMs, latency);
      assert.equal(result.estimatedP95LatencyMs, p95);
    });
  }

  for (const [burst, tier] of [[30, "excellent"], [160, "good"], [350, "borderline"], [600, "slow"]]) {
    test(`representative ${burst} ms workload is ${tier}`, () => {
      const result = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe()), metrics({ parallelBurstMs: burst, parallelP95Ms: burst }));
      assert.equal(result.realtimeTier, tier);
      assertFiniteNumbers(result);
      assert.ok(result.estimatedP95LatencyMs >= result.estimatedLatencyMs);
    });
  }

  for (const [burst, latency, tier] of [
    [129, 90, "excellent"], [130, 91, "good"],
    [245, 165, "good"], [246, 166, "borderline"],
    [483, 320, "borderline"], [484, 321, "slow"],
  ]) {
    test(`native latency ${latency} ms falls on the ${tier} side of the tier boundary`, () => {
      const result = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe()), metrics({ parallelBurstMs: burst, parallelP95Ms: burst }));
      assert.equal(result.estimatedLatencyMs, latency);
      assert.equal(result.realtimeTier, tier);
    });
  }

  for (const [ram, tier] of [[8, "comfortable"], [4, "moderate"], [2, "tight"], [undefined, "unknown"]]) {
    test(`RAM ${String(ram)} is classified as ${tier}`, () => {
      const result = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe({ deviceMemory: ram })), metrics());
      assert.equal(result.ramTier, tier);
      if (tier === "tight") {
        assert.equal(result.realtimeTier, "excellent");
        assert.equal(result.impactTier, "high");
        assert.equal(result.overallStatus, "typing_only");
        assert.equal(result.recommendation, "windows_x64_no_ai");
      }
    });
  }

  for (const [name, probe, raw, impact, status, recommendation] of [
    ["fast Windows x64", windowsProbe(), metrics(), "low", "optimal", "windows_x64"],
    ["Firefox with hidden RAM", windowsProbe({ userAgent: "Windows NT 10.0; Win64; x64; Firefox/140.0", deviceMemory: undefined }), metrics(), "low", "optimal", "windows_x64"],
    ["limited CPU headroom", windowsProbe({ hardwareConcurrency: 4 }), metrics({ parallelBurstMs: 240, parallelP95Ms: 250 }), "moderate", "good_with_notes", "windows_x64"],
    ["slow CPU", windowsProbe(), metrics({ parallelBurstMs: 500, parallelP95Ms: 550 }), "moderate", "typing_only", "windows_x64_no_ai"],
    ["unknown Windows architecture", windowsProbe({ userAgent: "Windows NT 10.0" }), metrics(), "low", "optimal", "windows_x64"],
    ["borderline latency with CPU headroom", windowsProbe(), metrics({ parallelBurstMs: 350, parallelP95Ms: 370 }), "low", "good_with_notes", "windows_x64"],
    ["Windows x86", windowsProbe({ userAgent: "Windows NT 10.0; Win32" }), metrics(), "low", "typing_only", "windows_x86"],
    ["Apple Silicon", macProbe({ gpuRenderer: "Apple M2", deviceMemory: 8 }), metrics(), "low", "good_with_notes", "macos_source"],
    ["Intel Mac", macProbe({ gpuRenderer: "Intel Iris", deviceMemory: 8 }), metrics(), "low", "typing_only", "macos_source"],
    ["Linux", { userAgent: "Linux x86_64", hardwareConcurrency: 8, deviceMemory: 8 }, metrics(), "low", "unsupported", "none"],
  ]) {
    test(`${name} yields the expected impact, verdict, and package`, () => {
      const result = compat.evaluateBenchmark(compat.detectEnvironment(probe), raw);
      assert.equal(result.impactTier, impact);
      assert.equal(result.overallStatus, status);
      assert.equal(result.recommendation, recommendation);
    });
  }

  test("Windows ARM64 includes emulation overhead and a qualified recommendation", () => {
    const x64 = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe()), metrics());
    const arm = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe({ userAgent: "Windows NT 10.0; ARM64" })), metrics());
    assert.ok(arm.estimatedLatencyMs > x64.estimatedLatencyMs);
    assert.ok(arm.estimatedP95LatencyMs > x64.estimatedP95LatencyMs);
    assert.equal(arm.overallStatus, "good_with_notes");
    assert.equal(arm.recommendation, "windows_x64");
  });

  test("a hidden tab discards frame measurements while preserving a fast desktop's optimal verdict", () => {
    const result = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe()), metrics({ tabWasHidden: true, droppedFrameRate: 1, loadedP95FrameMs: 1000 }));
    assert.equal(result.hasFrameMetrics, false);
    assert.equal(result.droppedFramePct, null);
    assert.equal(result.addedFrameDelayMs, null);
    assert.equal(result.overallStatus, "optimal");
    assert.equal(result.recommendation, "windows_x64");
  });

  for (const [name, probe, raw] of [
    ["slow CPU", windowsProbe(), metrics({ parallelBurstMs: 500, parallelP95Ms: 550 })],
    ["tight RAM", windowsProbe({ deviceMemory: 2 }), metrics()],
  ]) {
    test(`a hidden tab never upgrades the typing-only verdict for ${name}`, () => {
      const env = compat.detectEnvironment(probe);
      assert.equal(compat.evaluateBenchmark(env, raw).overallStatus, "typing_only");
      const result = compat.evaluateBenchmark(env, { ...raw, tabWasHidden: true });
      assert.equal(result.hasFrameMetrics, false);
      assert.equal(result.overallStatus, "typing_only");
      assert.equal(result.recommendation, "windows_x64_no_ai");
    });
  }

  test("main-thread fallback scales conservatively and never reports frame metrics", () => {
    const results = [1, 2, 4, 16].map((cores) => compat.evaluateBenchmark(
      compat.detectEnvironment(windowsProbe({ hardwareConcurrency: cores })),
      metrics({ workerMode: "main-thread-fallback", parallelBurstMs: 180, parallelP95Ms: 200 }),
    ));
    for (const result of results) {
      assert.equal(result.hasFrameMetrics, false);
      assert.equal(result.droppedFramePct, null);
      assert.equal(result.addedFrameDelayMs, null);
      assertFiniteNumbers(result);
    }
    assert.ok(results[0].estimatedLatencyMs > results[1].estimatedLatencyMs);
    assert.ok(results[1].estimatedLatencyMs > results[2].estimatedLatencyMs);
    assert.ok(results[2].estimatedLatencyMs > results[0].estimatedLatencyMs / 4);
    assert.equal(results[2].estimatedLatencyMs, results[3].estimatedLatencyMs);
  });

  test("a 12-thread Windows 11 desktop stays green despite high-refresh rAF noise", () => {
    const env = compat.detectEnvironment(windowsProbe({
      hardwareConcurrency: 12, deviceMemory: 32,
      userAgentData: { platform: "Windows", platformVersion: "13.0", architecture: "x86", bitness: "64" },
    }));
    assert.equal(env.osVersionCode, "11");
    assert.equal(env.cores, 12);
    assert.equal(env.ramGb, 32);
    const result = compat.evaluateBenchmark(env, metrics({
      parallelBurstMs: 61, parallelP95Ms: 70,
      baselineFrameMs: 17, loadedP95FrameMs: 42, droppedFrameRate: 0.47,
    }));
    assert.equal(result.hasFrameMetrics, true);
    assert.equal(result.addedFrameDelayMs, 25);
    assert.equal(result.droppedFramePct, 47);
    assert.equal(result.estimatedLatencyMs, 46);
    assert.equal(result.realtimeTier, "excellent");
    assert.equal(result.impactTier, "low");
    assert.equal(result.overallStatus, "optimal");
    assert.equal(result.recommendation, "windows_x64");
  });

  for (const [cores, impact, status] of [
    [undefined, "high", "typing_only"], [1, "high", "typing_only"],
    [2, "high", "typing_only"], [4, "high", "typing_only"],
    [5, "low", "optimal"], [8, "low", "optimal"], [12, "low", "optimal"],
  ]) {
    test(`severe frame freezes with ${String(cores)} cores yield ${impact} impact`, () => {
      const result = compat.evaluateBenchmark(
        compat.detectEnvironment(windowsProbe({ hardwareConcurrency: cores })),
        metrics({ baselineFrameMs: 16, loadedP95FrameMs: 96, droppedFrameRate: 0.6 }),
      );
      assert.equal(result.hasFrameMetrics, true);
      assert.equal(result.addedFrameDelayMs, 80);
      assert.equal(result.droppedFramePct, 60);
      assert.equal(result.impactTier, impact);
      assert.equal(result.overallStatus, status);
    });
  }

  for (const [name, raw] of [
    ["drops below the severe threshold", { loadedP95FrameMs: 96, droppedFrameRate: 0.59 }],
    ["delay below the severe threshold", { loadedP95FrameMs: 95.9, droppedFrameRate: 0.6 }],
    ["missing frame baseline", { baselineFrameMs: undefined, loadedP95FrameMs: 100, droppedFrameRate: 1 }],
    ["hidden tab", { tabWasHidden: true, loadedP95FrameMs: 100, droppedFrameRate: 1 }],
  ]) {
    test(`a four-thread PC avoids the freeze penalty for ${name}`, () => {
      const result = compat.evaluateBenchmark(
        compat.detectEnvironment(windowsProbe({ hardwareConcurrency: 4 })),
        metrics({ baselineFrameMs: 16, ...raw }),
      );
      assert.equal(result.impactTier, "low");
      assert.equal(result.overallStatus, "optimal");
    });
  }

  for (const [burst, cpuPct, impact] of [[230, 35, "low"], [240, 36, "moderate"], [440, 65, "moderate"], [450, 66, "high"]]) {
    test(`${cpuPct}% active CPU belongs to the ${impact} impact tier`, () => {
      const result = compat.evaluateBenchmark(
        compat.detectEnvironment(windowsProbe({ hardwareConcurrency: 4 })),
        metrics({ parallelBurstMs: burst, parallelP95Ms: burst }),
      );
      assert.equal(result.estimatedActiveCpuPct, cpuPct);
      assert.equal(result.impactTier, impact);
      if (impact === "high") {
        assert.equal(result.overallStatus, "typing_only");
        assert.equal(result.recommendation, "windows_x64_no_ai");
      }
    });
  }

  for (const [cores, memory, impact] of [
    [undefined, 8, "low"], [2, 8, "moderate"], [3, 8, "moderate"], [4, 8, "low"],
    [12, 4, "moderate"], [12, undefined, "low"], [12, 2, "high"],
  ]) {
    test(`fast CPU impact with ${String(cores)} cores and ${String(memory)} GB RAM is ${impact}`, () => {
      const result = compat.evaluateBenchmark(
        compat.detectEnvironment(windowsProbe({ hardwareConcurrency: cores, deviceMemory: memory })), metrics(),
      );
      assert.ok(result.estimatedActiveCpuPct <= 35);
      assert.equal(result.impactTier, impact);
    });
  }

  test("visible worker measurements report finite frame delay and drop percentage", () => {
    const result = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe()), metrics({ loadedP95FrameMs: 26.7, droppedFrameRate: 0.15 }));
    assert.equal(result.hasFrameMetrics, true);
    assert.equal(result.addedFrameDelayMs, 10);
    assert.equal(result.droppedFramePct, 15);
    assert.equal(result.impactTier, "low");
  });

  for (const [name, raw] of [["missing", undefined], ["null", null], ["empty", {}], ["non-object", "malformed"]]) {
    test(`${name} metrics do not throw or emit non-finite numbers`, () => {
      let result;
      assert.doesNotThrow(() => { result = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe()), raw); });
      assertFiniteNumbers(result);
    });
  }

  for (const field of ["workerCount", "burstCount", "parallelBurstMs", "parallelP95Ms", "singleThreadBurstMs", "singleThreadMops", "parallelMops", "baselineFrameMs", "loadedP95FrameMs", "droppedFrameRate"]) {
    for (const invalid of [0, -1, NaN, Infinity, "invalid"]) {
      test(`malformed ${field}=${String(invalid)} never throws or emits NaN`, () => {
        let result;
        assert.doesNotThrow(() => {
          result = compat.evaluateBenchmark(compat.detectEnvironment(windowsProbe()), metrics({ [field]: invalid }));
        });
        assertFiniteNumbers(result);
      });
    }
  }
});

describe("environment-only verdicts", () => {
  for (const [name, probe, status, recommendation] of [
    ["Windows x86", windowsProbe({ userAgent: "Windows NT 10.0; Win32" }), "typing_only", "windows_x86"],
    ["Intel macOS", macProbe({ gpuRenderer: "Intel Iris" }), "typing_only", "macos_source"],
    ["Windows 7", windowsProbe({ userAgent: "Windows NT 6.1; Win64; x64" }), "unsupported", "none"],
    ["Windows 8", windowsProbe({ userAgent: "Windows NT 6.2; Win64; x64" }), "unsupported", "none"],
    ["Windows 8.1", windowsProbe({ userAgent: "Windows NT 6.3; Win64; x64" }), "unsupported", "none"],
    ["Linux", { userAgent: "Linux x86_64" }, "unsupported", "none"],
    ["ChromeOS", { userAgent: "CrOS x86_64" }, "unsupported", "none"],
    ["Android", { userAgent: "Android 15" }, "unsupported", "none"],
    ["iOS", { userAgent: "iPhone" }, "unsupported", "none"],
    ["unknown", {}, "unsupported", "none"],
  ]) {
    test(name, () => {
      const result = compat.evaluateEnvironmentOnly(compat.detectEnvironment(probe));
      assert.equal(result.overallStatus, status);
      assert.equal(result.recommendation, recommendation);
    });
  }
});

function makeRelease() {
  const version = "1.2.3";
  const base = "https://github.com/dinhgia2106/VIMEK/releases";
  return {
    tag_name: `v${version}`,
    prerelease: false,
    html_url: `${base}/tag/v${version}`,
    published_at: "2026-11-20T10:15:30Z",
    assets: [`VIMEK-${version}-Windows-x64.zip`, `VIMEK-${version}-Windows-x86.zip`, `VIMEK-${version}-source.zip`, "SHA256SUMS.txt"].map((name) => ({
      name, size: 1_000_000, browser_download_url: `${base}/download/v${version}/${name}`,
    })),
  };
}

// A small structural reader is sufficient for the generated template; no DOM dependency is needed.
// Raw-text elements are consumed whole so markup-looking JSON cannot affect ancestry checks.
function htmlElements(html) {
  const elements = [];
  const stack = [];
  const tokens = /<!--[\s\S]*?-->|<(script|style)\b([^>]*)>([\s\S]*?)<\/\1\s*>|<\/?([a-z][\w:-]*)\b([^>]*)>/gi;
  const voidTags = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"]);
  for (const match of html.matchAll(tokens)) {
    if (match[0].startsWith("<!--")) continue;
    const tag = (match[1] || match[4]).toLowerCase();
    if (match[0].startsWith("</")) {
      const index = stack.findLastIndex((element) => element.tag === tag);
      if (index >= 0) stack.length = index;
      continue;
    }
    const attrs = {};
    const attrText = match[2] ?? match[5];
    for (const attr of attrText.matchAll(/([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g)) {
      attrs[attr[1].toLowerCase()] = attr[2] ?? attr[3] ?? attr[4] ?? "";
    }
    const element = { tag, attrs, ancestors: [...stack], text: match[3] ?? "" };
    elements.push(element);
    if (!match[1] && !voidTags.has(tag) && !/\/\s*>$/.test(match[0])) stack.push(element);
  }
  return elements;
}

function hasClass(element, className) {
  return (element.attrs.class || "").split(/\s+/).includes(className);
}

function requiredElement(elements, id) {
  const matches = elements.filter((element) => element.attrs.id === id);
  assert.equal(matches.length, 1, `expected exactly one #${id}`);
  return matches[0];
}

// Pin required runtime names so a shared omission in both languages cannot pass parity checks.
const REQUIRED_RUNTIME_KEYS = {
  status: ["waiting", "checking", "running", "done", "skipped", "stopped", "pass", "warn", "fail", "error"],
  osNames: ["windows_11", "windows_10", "windows_10_11", "windows_8_1", "windows_8", "windows_7", "windows_legacy", "windows_unknown", "macos", "macos_version", "linux", "chromeos", "android", "ios", "unknown"],
  archNames: ["x64", "x86", "arm64", "arm64_mac", "x64_mac", "unknown"],
  platformNotes: ["full_windows_x64", "windows_arm64", "windows_unknown_arch", "windows_x86", "windows_legacy", "macos_arm64", "macos_x64", "macos_legacy", "macos_unknown_arch", "unsupported_os"],
  progress: ["step1", "initWorkers", "singleThread", "baselineFrames", "parallelBurst", "fallbackRun"],
  realtimeTiers: ["excellent", "good", "borderline", "slow"],
  impactTiers: ["low", "moderate", "high"],
  metrics: ["latencyPrimary", "realtimeNotes", "impactNotes"],
  verdicts: ["optimal", "good_with_notes_win", "good_with_notes_arm64", "good_with_notes_macos", "typing_only_perf", "typing_only_x86", "typing_only_macos_intel", "typing_only_macos_legacy", "unsupported_legacy_win", "unsupported_os"],
  cta: ["windows_x64", "windows_x64_no_ai", "windows_x86", "macos_source", "none"],
};

function translationKeys(value, prefix = "") {
  assert.ok(value && typeof value === "object" && !Array.isArray(value), `${prefix || "translations"} must be an object`);
  const keys = Object.keys(value).sort();
  assert.ok(keys.length > 0, `${prefix || "translations"} must not be empty`);
  return keys.flatMap((key) => {
    const location = prefix ? `${prefix}.${key}` : key;
    const child = value[key];
    if (child && typeof child === "object") return [location, ...translationKeys(child, location)];
    assert.equal(typeof child, "string", `${location} must be a translated string`);
    assert.ok(child.trim().length > 0, `${location} must not be blank`);
    assert.doesNotMatch(child, /\{\{[A-Z_]+\}\}/, `${location} must be rendered`);
    return [location];
  });
}

describe("website compatibility integration", () => {
  let outputDir;
  const pages = new Map();

  before(async () => {
    outputDir = await mkdtemp(path.join(os.tmpdir(), "vimek-compat-test-"));
    await buildSite({ rootDir, outputDir, release: makeRelease() });
    for (const file of ["index.html", "en/index.html", "privacy.html", "en/privacy.html"]) {
      const html = await readFile(path.join(outputDir, file), "utf8");
      pages.set(file, { html, elements: htmlElements(html) });
    }
  });

  after(async () => {
    if (outputDir) await rm(outputDir, { recursive: true, force: true });
  });

  test("all compatibility scripts are copied as nonempty files", async () => {
    for (const name of ["compat-core.js", "compat-ui.js", "compat-worker.js"]) {
      const info = await stat(path.join(outputDir, name));
      assert.ok(info.isFile() && info.size > 0, `${name} must be copied`);
    }
    assert.equal(await readFile(path.join(outputDir, "compat-core.js"), "utf8"), coreSource);
    assert.equal(await readFile(path.join(outputDir, "compat-worker.js"), "utf8"), workerSource);
  });

  for (const [file, prefix, lang] of [["index.html", "", "vi"], ["en/index.html", "../", "en"]]) {
    test(`${file} references existing compatibility assets relative to its language root`, async () => {
      const { elements } = pages.get(file);
      assert.equal(elements.find((element) => element.tag === "html").attrs.lang, lang);
      for (const name of ["compat-core.js", "compat-ui.js"]) {
        const scripts = elements.filter((element) => element.tag === "script" && element.attrs.src === `${prefix}${name}`);
        assert.equal(scripts.length, 1, `expected a script reference to ${prefix}${name}`);
        assert.ok((await stat(path.resolve(outputDir, path.dirname(file), scripts[0].attrs.src))).isFile());
      }
      const panel = requiredElement(elements, "compat-panel");
      assert.equal(panel.attrs["data-worker-src"], `${prefix}compat-worker.js`);
      assert.ok((await stat(path.resolve(outputDir, path.dirname(file), panel.attrs["data-worker-src"]))).isFile());
    });

    test(`${file} places the accessible trigger and initially hidden panel inside the hero`, () => {
      const { elements } = pages.get(file);
      const trigger = requiredElement(elements, "compat-trigger");
      assert.equal(trigger.tag, "button");
      assert.equal(trigger.attrs["aria-controls"], "compat-panel");
      assert.equal(trigger.attrs["aria-expanded"], "false");
      assert.ok(Object.hasOwn(trigger.attrs, "hidden"), "the trigger must remain hidden without JavaScript");
      const actions = trigger.ancestors.findLast((element) => hasClass(element, "actions"));
      assert.ok(actions, "trigger must be inside .actions");
      const hero = actions.ancestors.findLast((element) => hasClass(element, "hero"));
      assert.ok(hero, "actions must be inside .hero");
      const panel = requiredElement(elements, "compat-panel");
      assert.ok(panel.ancestors.includes(hero), "panel must share the trigger's hero");
      assert.ok(Object.hasOwn(panel.attrs, "hidden"));
      assert.equal(panel.attrs.role, "region");
      assert.equal(panel.attrs["aria-labelledby"], "compat-title");
      const title = requiredElement(elements, "compat-title");
      assert.ok(title.ancestors.includes(panel), "the accessible title must belong to the panel");
    });

    test(`${file} embeds complete, nonempty JSON translations safely`, () => {
      const { elements } = pages.get(file);
      const script = requiredElement(elements, "compat-i18n");
      assert.equal(script.tag, "script");
      assert.equal(script.attrs.type, "application/json");
      assert.doesNotMatch(script.text, /<\/script\b/i);
      const translations = JSON.parse(script.text);
      translationKeys(translations);
      for (const [key, requiredSubkeys] of Object.entries(REQUIRED_RUNTIME_KEYS)) {
        assert.ok(Object.hasOwn(translations, key), `required runtime group ${key}`);
        translationKeys(translations[key], key);
        for (const subkey of requiredSubkeys) {
          assert.ok(Object.hasOwn(translations[key], subkey), `${key}.${subkey} is required`);
        }
      }
      assert.deepEqual(Object.keys(translations.metrics).sort(), ["impactNotes", "latencyPrimary", "realtimeNotes"]);
      for (const [group, tiers] of [["realtimeNotes", REQUIRED_RUNTIME_KEYS.realtimeTiers], ["impactNotes", REQUIRED_RUNTIME_KEYS.impactTiers]]) {
        assert.deepEqual(Object.keys(translations.metrics[group]).sort(), [...tiers].sort(), `metrics.${group} must cover every tier`);
        for (const tier of tiers) {
          assert.equal(typeof translations.metrics[group][tier], "string");
          assert.ok(translations.metrics[group][tier].trim());
        }
      }
      for (const verdict of REQUIRED_RUNTIME_KEYS.verdicts) {
        for (const field of ["badge", "title", "body"]) {
          const copy = translations.verdicts[verdict]?.[field];
          assert.equal(typeof copy, "string", `verdicts.${verdict}.${field} is required`);
          assert.ok(copy.trim(), `verdicts.${verdict}.${field} must not be blank`);
        }
      }
      for (const key of ["cpuValue", "cpuUnknown", "ramCappedValue", "ramValue", "ramUnknown", "skippedNote", "stoppedNote", "readyNote", "errorRun"]) {
        assert.equal(typeof translations[key], "string", `${key} is required`);
        assert.ok(translations[key].trim());
      }
    });

    test(`${file} presents two simple indicator cards and only one latency value`, () => {
      const { elements } = pages.get(file);
      const metrics = requiredElement(elements, "compat-metrics");
      const realtimeCard = requiredElement(elements, "compat-realtime-card");
      const impactCard = requiredElement(elements, "compat-impact-card");
      for (const card of [realtimeCard, impactCard]) {
        assert.ok(card.ancestors.includes(metrics));
        assert.ok(hasClass(card, "compat-metric-card"));
        assert.equal(card.attrs["data-tone"], "neutral");
      }
      for (const [id, card] of [
        ["compat-realtime-badge", realtimeCard], ["compat-realtime-primary", realtimeCard],
        ["compat-realtime-note", realtimeCard], ["compat-impact-badge", impactCard], ["compat-impact-note", impactCard],
      ]) {
        assert.ok(requiredElement(elements, id).ancestors.includes(card), `${id} must belong to its card`);
      }
      const descendants = elements.filter((element) => element.ancestors.includes(metrics));
      assert.deepEqual(descendants.filter((element) => hasClass(element, "compat-metric-value")).map((element) => element.attrs.id), ["compat-realtime-primary"]);
      assert.equal(descendants.filter((element) => hasClass(element, "compat-metric-card")).length, 2);
      assert.equal(descendants.some((element) => element.tag === "ul" || element.tag === "ol"), false);
      for (const id of ["compat-realtime-details", "compat-impact-primary", "compat-impact-details"]) {
        assert.equal(elements.some((element) => element.attrs.id === id), false, `${id} must be removed`);
      }
    });
  }

  test("Vietnamese and English translations have identical key structures", () => {
    const keys = ["index.html", "en/index.html"].map((file) => translationKeys(
      JSON.parse(requiredElement(pages.get(file).elements, "compat-i18n").text),
    ));
    assert.deepEqual(keys[0], keys[1]);
  });

  for (const file of ["privacy.html", "en/privacy.html"]) {
    test(`${file} excludes the checker panel and UI script`, () => {
      const { elements } = pages.get(file);
      assert.equal(elements.some((element) => element.attrs.id === "compat-panel"), false);
      assert.equal(elements.some((element) => element.tag === "script" && /(?:^|\/)compat-ui\.js(?:[?#]|$)/.test(element.attrs.src || "")), false);
    });
  }

  test("the shipped compatibility UI never uses HTML assignment sinks", async () => {
    // Check the shipped asset as well as the source exercised by the UI harness.
    const source = await readFile(path.join(outputDir, "compat-ui.js"), "utf8");
    assert.equal(source, uiSource);
    assert.doesNotMatch(source, /\b(?:innerHTML|outerHTML)\b/);
  });
});

function eventTarget() {
  const listeners = new Map();
  return {
    addEventListener(type, listener) {
      if (!listeners.has(type)) listeners.set(type, new Set());
      listeners.get(type).add(listener);
    },
    removeEventListener(type, listener) {
      listeners.get(type)?.delete(listener);
    },
    emit(type, event = {}) {
      for (const listener of [...(listeners.get(type) || [])]) {
        listener.call(this, { type, target: this, ...event });
      }
    },
  };
}

function uiSandbox(html, { hash = "", holdInit = false, workerThrows = false, highEntropy, probe = {}, benchmarkMetrics } = {}) {
  let now = 0;
  let nextTimerId = 1;
  const tasks = new Map();
  const workers = [];
  const kernelCalls = [];
  const evaluations = [];
  let workerAttempts = 0;
  let kernelCreations = 0;
  const schedule = (callback, delay = 0) => {
    const id = nextTimerId++;
    tasks.set(id, { callback, at: now + Math.max(0, Number(delay) || 0) });
    return id;
  };

  const document = { ...eventTarget(), documentElement: { lang: "en" }, activeElement: null, hidden: false };
  function element(tag, attrs = {}, text = "") {
    const classes = new Set((attrs.class || "").split(/\s+/).filter(Boolean));
    const node = {
      ...eventTarget(), tagName: tag.toUpperCase(), attrs: { ...attrs },
      hidden: Object.hasOwn(attrs, "hidden"), dataset: {}, style: {}, children: [],
      classList: { add: (...names) => names.forEach((name) => classes.add(name)), remove: (...names) => names.forEach((name) => classes.delete(name)) },
      getAttribute(name) { return this.attrs[name] ?? null; },
      setAttribute(name, value) { this.attrs[name] = String(value); },
      replaceChildren(...children) { this.children = children; text = ""; },
      focus() { if (!this.hidden) document.activeElement = this; },
      scrollIntoView() {},
      click() { this.emit("click"); },
      getContext() { return null; },
      get textContent() { return text + this.children.map((child) => child.textContent).join(""); },
      set textContent(value) { text = String(value ?? ""); this.children = []; },
    };
    for (const [key, value] of Object.entries(attrs)) {
      if (key.startsWith("data-")) {
        node.dataset[key.slice(5).replace(/-([a-z])/g, (_, letter) => letter.toUpperCase())] = value;
      }
    }
    return node;
  }
  const nodes = htmlElements(html).map((entry) => element(entry.tag, entry.attrs, entry.text));
  document.getElementById = (id) => nodes.find((node) => node.attrs.id === id) || null;
  document.createElement = (tag) => element(tag);
  document.querySelector = (selector) => {
    const kind = selector.match(/^\[data-download="([^"]+)"\]$/)?.[1];
    return nodes.find((node) => kind && node.attrs["data-download"] === kind) || null;
  };

  class FakeWorker {
    constructor(url) {
      workerAttempts += 1;
      if (workerThrows) throw new Error("Workers blocked by browser policy");
      Object.assign(this, eventTarget());
      this.url = url;
      this.terminated = false;
      this.messages = [];
      this.pendingInit = [];
      workers.push(this);
    }
    postMessage(message) {
      this.messages.push({ ...message });
      if (message.type === "init" && holdInit) this.pendingInit.push(message);
      else schedule(() => this.reply(message), 2);
    }
    reply(message) {
      if (this.terminated) return;
      this.emit("message", { data: {
        type: message.type === "init" ? "ready" : "done",
        id: message.id, workerId: message.workerId, elapsedMs: 4, checksum: 123,
      } });
    }
    releaseInit() {
      for (const message of this.pendingInit.splice(0)) this.reply(message);
    }
    terminate() { this.terminated = true; }
  }

  // Keep real detection/scoring, replacing only the costly kernel with timed observable work.
  const uiCompat = {
    ...compat,
    createKernelState(seed) { kernelCreations += 1; return { seed }; },
    runWorkloadUnits(state, start, units) {
      kernelCalls.push({ seed: state.seed, start, units });
      now += Math.max(1, units) * 0.25;
      return state.seed + start + units + 1;
    },
    evaluateBenchmark(env, raw) {
      // Inject sample timings for rendering tests without depending on fake-clock speeds.
      const samples = { ...raw, ...benchmarkMetrics };
      evaluations.push(samples);
      return compat.evaluateBenchmark(env, samples);
    },
  };
  const navigator = windowsProbe({ platform: "Win32", ...probe });
  if (highEntropy) {
    navigator.userAgentData = { platform: "Windows", getHighEntropyValues: () => highEntropy };
  }
  const context = vm.createContext({
    ...eventTarget(), document, navigator, URL, Worker: FakeWorker,
    location: { href: `https://vimek.example/en/${hash}`, hash },
    performance: { now: () => now }, VimekCompat: uiCompat,
    setTimeout: schedule, clearTimeout: (id) => tasks.delete(id),
    requestAnimationFrame: (callback) => schedule(() => callback(now), 16),
    cancelAnimationFrame: (id) => tasks.delete(id),
  });
  context.window = context;

  async function flushMicrotasks() {
    for (let i = 0; i < 12; i++) await Promise.resolve();
  }
  async function runUntil(predicate, label) {
    for (let i = 0; i < 2500; i++) {
      await flushMicrotasks();
      if (predicate()) return;
      assert.ok(tasks.size, `no scheduled task can reach: ${label}`);
      const [id, task] = [...tasks].sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0];
      tasks.delete(id);
      now = Math.max(now, task.at);
      task.callback();
    }
    assert.fail(`virtual scheduler exceeded its limit: ${label}`);
  }
  return {
    document, workers, kernelCalls, evaluations,
    get workerAttempts() { return workerAttempts; },
    get kernelCreations() { return kernelCreations; },
    get i18n() { return JSON.parse(document.getElementById("compat-i18n").textContent); },
    get: (id) => document.getElementById(`compat-${id}`),
    boot: () => vm.runInContext(uiSource, context, { filename: "compat-ui.js", timeout: 1000 }),
    flushMicrotasks, runUntil,
    runUntilIdle: () => runUntil(() => tasks.size === 0, "all scheduled work settles"),
    dispose() {
      context.emit("pagehide");
      for (const worker of workers) worker.terminate();
      tasks.clear();
    },
  };
}

describe("compatibility UI runner", () => {
  let html;
  before(async () => {
    const outputDir = await mkdtemp(path.join(os.tmpdir(), "vimek-compat-ui-test-"));
    try {
      await buildSite({ rootDir, outputDir, release: makeRelease() });
      html = await readFile(path.join(outputDir, "en/index.html"), "utf8");
    } finally {
      await rm(outputDir, { recursive: true, force: true });
    }
  });

  function harness(t, options) {
    const runner = uiSandbox(html, options);
    t.after(() => runner.dispose());
    return runner;
  }

  test("boot reveals the progressively enhanced trigger without starting a run", (t) => {
    const runner = harness(t);
    assert.equal(runner.get("trigger").hidden, true);
    runner.boot();
    assert.equal(runner.get("trigger").hidden, false);
    assert.equal(runner.get("panel").hidden, true);
    assert.equal(runner.workerAttempts, 0);
    assert.equal(runner.kernelCreations, 0);
  });

  for (const outcome of ["finish", "stop"]) {
    test(`rerun during delayed worker initialization leaks no workers when the new run ${outcome}s`, async (t) => {
      const runner = harness(t, { holdInit: true });
      runner.boot();
      runner.get("trigger").click();
      await runner.runUntil(() => runner.workers.length > 0, "first run creates workers");
      const firstCount = runner.workers.length;
      assert.ok(runner.workers.every((worker) => worker.pendingInit.length === 1));

      // Programmatic activation exercises restart even while the rerun button is hidden.
      runner.get("rerun").click();
      await runner.runUntil(() => runner.workers.length > firstCount, "replacement run creates workers");
      const secondWorkers = runner.workers.slice(firstCount);
      assert.ok(secondWorkers.every((worker) => !worker.terminated));
      // Deliver delayed replies only after the replacement has started.
      for (const worker of runner.workers) worker.releaseInit();
      await runner.flushMicrotasks();
      if (outcome === "stop") {
        runner.get("stop").click();
      } else {
        await runner.runUntil(() => !runner.get("metrics").hidden, "replacement run renders metrics");
        assert.equal(runner.get("bench-badge").textContent, runner.i18n.status.done);
        assert.equal(runner.evaluations.length, 1, "only the replacement run may publish results");
      }
      await runner.runUntilIdle();
      assert.ok(runner.workers.every((worker) => worker.terminated), "every worker from both runs must be terminated before teardown");
      assert.equal(runner.workers.filter((worker) => !worker.terminated).length, 0);
      assert.equal(runner.get("stop").hidden, true);
    });
  }

  test("a throwing Worker constructor falls back and renders metrics and verdict", async (t) => {
    const runner = harness(t, { workerThrows: true });
    runner.boot();
    runner.get("trigger").click();
    await runner.runUntil(() => !runner.get("metrics").hidden, "fallback renders metrics");
    assert.ok(runner.workerAttempts > 0, "worker construction must actually be attempted");
    assert.equal(runner.workers.length, 0);
    assert.ok(runner.kernelCreations > 0 && runner.kernelCalls.length > 0, "fallback must execute CPU work");
    assert.equal(runner.evaluations.length, 1);
    assert.equal(runner.evaluations[0].workerMode, "main-thread-fallback");
    assert.equal(runner.get("bench-badge").textContent, runner.i18n.status.done);
    assert.ok(runner.get("realtime-primary").textContent.trim());
    assert.ok(runner.get("realtime-note").textContent.trim());
    assert.ok(runner.get("impact-note").textContent.trim());
    assert.equal(runner.get("realtime-card").dataset.tone, "ok");
    assert.equal(runner.get("impact-card").dataset.tone, "ok");
    assert.equal(runner.get("verdict").hidden, false);
    assert.ok(runner.get("verdict-title").textContent.trim());
    assert.ok(runner.get("verdict-body").textContent.trim());
    assert.ok(runner.get("verdict-cta").getAttribute("href"));
    await runner.runUntilIdle();
  });

  for (const fixture of [
    { name: "noisy high-refresh desktop", cores: 12, ram: 32, burst: 61, latency: 46, realtime: "excellent", impact: "low", realtimeTone: "ok", impactTone: "ok" },
    { name: "good latency with moderate RAM", cores: 8, ram: 4, burst: 200, latency: 136, realtime: "good", impact: "moderate", realtimeTone: "ok", impactTone: "warn" },
    { name: "borderline latency", cores: 8, ram: 8, burst: 350, latency: 234, realtime: "borderline", impact: "low", realtimeTone: "warn", impactTone: "ok" },
    { name: "slow latency with tight RAM", cores: 8, ram: 2, burst: 500, latency: 331, realtime: "slow", impact: "high", realtimeTone: "bad", impactTone: "bad" },
  ]) {
    test(`${fixture.name} renders latency, matching notes, and the correct indicator colors`, async (t) => {
      const runner = harness(t, {
        probe: { hardwareConcurrency: fixture.cores, deviceMemory: fixture.ram },
        benchmarkMetrics: metrics({
          parallelBurstMs: fixture.burst, parallelP95Ms: fixture.burst,
          baselineFrameMs: 17, loadedP95FrameMs: 42, droppedFrameRate: 0.47,
        }),
      });
      runner.boot();
      runner.get("trigger").click();
      await runner.runUntil(() => !runner.get("metrics").hidden, "simplified metrics are rendered");
      const copy = runner.i18n;
      assert.equal(runner.get("realtime-primary").textContent, copy.metrics.latencyPrimary.replace("{ms}", String(fixture.latency)));
      assert.equal(runner.get("realtime-badge").textContent, copy.realtimeTiers[fixture.realtime]);
      assert.equal(runner.get("realtime-card").dataset.tone, fixture.realtimeTone);
      assert.equal(runner.get("realtime-badge").dataset.tone, fixture.realtimeTone);
      assert.equal(runner.get("realtime-note").textContent, copy.metrics.realtimeNotes[fixture.realtime]);
      assert.equal(runner.get("impact-badge").textContent, copy.impactTiers[fixture.impact]);
      assert.equal(runner.get("impact-card").dataset.tone, fixture.impactTone);
      assert.equal(runner.get("impact-badge").dataset.tone, fixture.impactTone);
      assert.equal(runner.get("impact-note").textContent, copy.metrics.impactNotes[fixture.impact]);
      if (fixture.name === "noisy high-refresh desktop") {
        assert.equal(runner.get("verdict-badge").textContent, copy.verdicts.optimal.badge);
        assert.equal(runner.get("verdict").dataset.tone, "ok");
      }
      await runner.runUntilIdle();
      assert.ok(runner.workers.length > 0);
      assert.ok(runner.workers.every((worker) => worker.terminated));
    });
  }

  test("Stop during Step 1 stops both badges and focuses Rerun despite a late probe", async (t) => {
    let resolveProbe;
    const highEntropy = new Promise((resolve) => { resolveProbe = resolve; });
    const runner = harness(t, { highEntropy });
    runner.boot();
    runner.get("trigger").click();
    await runner.flushMicrotasks();
    assert.equal(runner.get("env-badge").textContent, runner.i18n.status.checking);
    runner.get("stop").click();
    const assertStopped = () => {
      assert.equal(runner.get("env-badge").textContent, runner.i18n.status.stopped);
      assert.equal(runner.get("bench-badge").textContent, runner.i18n.status.stopped);
      assert.equal(runner.get("rerun").hidden, false);
      assert.equal(runner.document.activeElement, runner.get("rerun"));
    };
    assertStopped();
    resolveProbe({ platform: "Windows", platformVersion: "13.0", architecture: "x86", bitness: "64" });
    await runner.runUntilIdle();
    assertStopped();
    assert.equal(runner.workerAttempts, 0);
    assert.equal(runner.kernelCreations, 0);
  });

  test("Stop during Step 2 preserves Step 1 and focuses Rerun", async (t) => {
    const runner = harness(t, { holdInit: true });
    runner.boot();
    runner.get("trigger").click();
    await runner.runUntil(() => runner.workers.length > 0, "Step 2 awaits initialization");
    const completedEnvBadge = runner.get("env-badge").textContent;
    assert.equal(completedEnvBadge, runner.i18n.status.pass);
    assert.equal(runner.get("bench-badge").textContent, runner.i18n.status.running);
    runner.get("stop").click();
    await runner.runUntilIdle();
    assert.equal(runner.get("env-badge").textContent, completedEnvBadge);
    assert.equal(runner.get("bench-badge").textContent, runner.i18n.status.stopped);
    assert.equal(runner.get("rerun").hidden, false);
    assert.equal(runner.document.activeElement, runner.get("rerun"));
    assert.ok(runner.workers.every((worker) => worker.terminated));
    assert.equal(runner.evaluations.length, 0);
  });

  test("Close terminates workers, hides the panel, and returns focus to the trigger", async (t) => {
    const runner = harness(t, { holdInit: true });
    runner.boot();
    runner.get("trigger").click();
    await runner.runUntil(() => runner.workers.length > 0, "workers are pending before Close");
    assert.equal(runner.get("panel").hidden, false);
    assert.equal(runner.get("trigger").getAttribute("aria-expanded"), "true");
    runner.get("close").click();
    for (const worker of runner.workers) worker.releaseInit();
    await runner.runUntilIdle();
    assert.ok(runner.workers.every((worker) => worker.terminated));
    assert.equal(runner.get("panel").hidden, true);
    assert.equal(runner.get("trigger").getAttribute("aria-expanded"), "false");
    assert.equal(runner.document.activeElement, runner.get("trigger"));
    assert.equal(runner.evaluations.length, 0);
  });

  test("#compat boot opens Step 1 without automatically starting CPU work", async (t) => {
    const runner = harness(t, { hash: "#compat" });
    runner.boot();
    await runner.runUntilIdle();
    assert.equal(runner.get("panel").hidden, false);
    assert.equal(runner.get("trigger").getAttribute("aria-expanded"), "true");
    assert.equal(runner.get("env-badge").textContent, runner.i18n.status.pass);
    assert.equal(runner.get("bench-badge").textContent, runner.i18n.status.waiting);
    assert.equal(runner.get("skipped-note").textContent, runner.i18n.readyNote);
    assert.equal(runner.get("run-anyway").hidden, false);
    assert.equal(runner.get("metrics").hidden, true);
    assert.equal(runner.workerAttempts, 0);
    assert.equal(runner.kernelCreations, 0);
    assert.equal(runner.kernelCalls.length, 0);
    assert.equal(runner.evaluations.length, 0);
  });
});
