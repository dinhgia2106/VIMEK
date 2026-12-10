// Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Pure environment detection, simulated INT8 neural-network workload, and scoring logic
// for the VIMEK browser compatibility checker. Works in browsers, Web Workers, and Node.js.
(function (root, factory) {
  if (typeof module === "object" && module.exports) {
    module.exports = factory();
  } else {
    root.VimekCompat = factory();
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  // Synthetic workload sized to approximate VIMEK's on-device AI suggestions.
  const MODEL_THREADS = 4;
  const SLAB_BYTES = 8 * 1024 * 1024; // 8 MB per worker -> 32 MB across 4 workers
  const UNIT_SEQ_LEN = 16;
  const UNIT_D_IN = 256;
  const UNIT_D_OUT = 128;
  const UNIT_LAYERS = 4;
  // Each linear layer does seq * dOut * dIn multiply-adds (= 2 ops per MAC).
  const UNIT_LINEAR_OPS = UNIT_LAYERS * UNIT_SEQ_LEN * UNIT_D_OUT * UNIT_D_IN * 2; // 4,194,304 ops
  const TOTAL_BURST_UNITS = 64; // Divisible cleanly by 1, 2, 4; ~268.4M INT8 ops per simulated burst
  const TYPING_BURST_INTERVAL_MS = 450; // Realistic active typing suggestion cadence (~2.2 bursts/sec; 0% idle)
  const BASE_NATIVE_OVERHEAD_MS = 6; // Tokenization, decoding, ORT dispatch floor

  // Minimal valid WebAssembly module containing a v128.const SIMD128 instruction.
  // Used with WebAssembly.validate() to detect 128-bit SIMD vector support without executing code.
  const WASM_SIMD_PROBE = new Uint8Array([
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
    0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7b,
    0x03, 0x02, 0x01, 0x00,
    0x0a, 0x16, 0x01, 0x14, 0x00,
    0xfd, 0x0c,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x0b,
  ]);

  function clamp(value, min, max) {
    if (!Number.isFinite(value)) return min;
    return Math.min(max, Math.max(min, value));
  }

  function percentile(values, p) {
    if (!Array.isArray(values) || values.length === 0) return 0;
    const sorted = values
      .filter((v) => typeof v === "number" && Number.isFinite(v))
      .sort((a, b) => a - b);
    if (sorted.length === 0) return 0;
    const idx = clamp(Math.floor((sorted.length - 1) * p), 0, sorted.length - 1);
    return sorted[idx];
  }

  function median(values) {
    if (!Array.isArray(values) || values.length === 0) return 0;
    const sorted = values
      .filter((v) => typeof v === "number" && Number.isFinite(v))
      .sort((a, b) => a - b);
    if (sorted.length === 0) return 0;
    const mid = Math.floor(sorted.length / 2);
    return sorted.length % 2 === 1 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
  }

  function detectWasmSimd() {
    try {
      return typeof WebAssembly === "object" && typeof WebAssembly.validate === "function"
        ? WebAssembly.validate(WASM_SIMD_PROBE)
        : false;
    } catch {
      return false;
    }
  }

  function parseMajorVersion(versionString) {
    if (typeof versionString !== "string" || !versionString.trim()) return null;
    const match = versionString.trim().match(/^(\d+)(?:\.(\d+))?/);
    if (!match) return null;
    return {
      major: Number.parseInt(match[1], 10),
      minor: match[2] !== undefined ? Number.parseInt(match[2], 10) : 0,
    };
  }

  function detectMacArchFromRenderer(gpuRenderer) {
    if (typeof gpuRenderer !== "string" || !gpuRenderer.trim()) return "unknown";
    const text = gpuRenderer.toLowerCase();
    // Safari masks UNMASKED_RENDERER_WEBGL to bare "Apple GPU" on both Intel and Apple Silicon Macs,
    // so only explicit Apple Silicon chip names (e.g. "Apple M2") classify as arm64.
    if (/\bapple\s+m\d/i.test(text) || text.includes("apple silicon")) {
      return "arm64";
    }
    if (/\b(intel|amd|radeon|nvidia|geforce)\b/i.test(text)) {
      return "x64";
    }
    return "unknown";
  }

  function normalizePositiveNumber(value) {
    return typeof value === "number" && Number.isFinite(value) && value > 0 ? value : null;
  }

  function finitePositive(value, fallback) {
    const num = Number(value);
    return Number.isFinite(num) && num > 0 ? num : fallback;
  }

  function finiteNonNegative(value, fallback) {
    const num = Number(value);
    return Number.isFinite(num) && num >= 0 ? num : fallback;
  }

  /**
   * Classifies OS, architecture, hardware headroom, and VIMEK compatibility from a browser probe.
   * Pure and deterministic so tests can pass synthetic probes directly.
   */
  function detectEnvironment(probe) {
    const p = probe && typeof probe === "object" ? probe : {};
    const ua = String(p.userAgent || "");
    const navPlatform = String(p.platform || "");
    const maxTouchPoints = Number(p.maxTouchPoints || 0);
    const uad = p.userAgentData && typeof p.userAgentData === "object" ? p.userAgentData : null;
    const uadPlatform = String((uad && uad.platform) || "").trim();
    const uadVersion = String((uad && uad.platformVersion) || "").trim();
    const uadArch = String((uad && uad.architecture) || "").toLowerCase().trim();
    const uadBitness = String((uad && uad.bitness) || "").trim();
    const uadWow64 = Boolean(uad && uad.wow64);
    const uadMobile = Boolean(uad && uad.mobile);

    const coresRaw = normalizePositiveNumber(p.hardwareConcurrency);
    const cores = coresRaw !== null ? Math.round(coresRaw) : null;
    const ramGb = normalizePositiveNumber(p.deviceMemory);
    const ramCapped = ramGb === 8;

    let osFamily = "unknown";
    let osVersionCode = null; // e.g. "11", "10", "10-11", "8.1", "8", "7", "14", "13"
    let arch = "unknown";
    let isMobile = false;

    const uadPlatformLower = uadPlatform.toLowerCase();

    // 1. Mobile OS detection first (iOS, iPadOS desktop-mode masquerading as Mac, Android).
    if (
      uadPlatformLower === "android" ||
      /Android/i.test(ua)
    ) {
      osFamily = "android";
      isMobile = true;
      arch = /arm64|aarch64/i.test(ua) || uadArch === "arm" ? "arm64" : "unknown";
    } else if (
      uadPlatformLower === "ios" ||
      /iPhone|iPad|iPod/i.test(ua) ||
      ((/Macintosh|MacIntel/i.test(ua) || /MacIntel/i.test(navPlatform)) && maxTouchPoints > 1)
    ) {
      osFamily = "ios";
      isMobile = true;
      arch = "arm64";
    } else if (uadPlatformLower === "windows" || /Windows/i.test(ua) || /^Win/i.test(navPlatform)) {
      osFamily = "windows";
      isMobile = uadMobile && /Windows Phone/i.test(ua);

      // Windows version via UA-CH platformVersion (Microsoft/Chromium standard):
      // major >= 13 => Windows 11; 1..12 => Windows 10; 0.3 => 8.1; 0.2 => 8; 0.1 => 7.
      const parsedVer = parseMajorVersion(uadVersion);
      if (parsedVer !== null) {
        if (parsedVer.major >= 13) osVersionCode = "11";
        else if (parsedVer.major >= 1) osVersionCode = "10";
        else if (parsedVer.minor >= 3) osVersionCode = "8.1";
        else if (parsedVer.minor === 2) osVersionCode = "8";
        else if (parsedVer.minor === 1) osVersionCode = "7";
        else osVersionCode = "legacy";
      } else {
        const ntMatch = ua.match(/Windows NT (\d+\.\d+)/i);
        if (ntMatch) {
          const nt = ntMatch[1];
          if (nt === "10.0") osVersionCode = "10-11";
          else if (nt === "6.3") osVersionCode = "8.1";
          else if (nt === "6.2") osVersionCode = "8";
          else if (nt === "6.1") osVersionCode = "7";
          else if (Number.parseFloat(nt) > 10.0) osVersionCode = "11";
          else osVersionCode = "legacy";
        }
      }

      // Windows CPU architecture: UA-CH takes precedence; WOW64 means 32-bit browser on 64-bit Windows.
      if (uadArch === "arm") {
        arch = uadBitness === "32" ? "x86" : "arm64";
      } else if (uadArch === "x86") {
        if (uadBitness === "64" || uadWow64) arch = "x64";
        else if (uadBitness === "32") arch = "x86";
      }
      if (arch === "unknown") {
        if (/\b(ARM64|AArch64)\b/i.test(ua)) arch = "arm64";
        else if (/\b(Win64|x64|WOW64|x86_64|AMD64)\b/i.test(ua)) arch = "x64";
        else if (/\b(Win32|i686|i386)\b/i.test(ua)) arch = "x86";
      }
    } else if (
      uadPlatformLower === "macos" ||
      /Mac OS X|Macintosh/i.test(ua) ||
      /^Mac/i.test(navPlatform)
    ) {
      osFamily = "macos";
      const parsedVer = parseMajorVersion(uadVersion);
      if (parsedVer !== null && parsedVer.major >= 10) {
        osVersionCode = String(parsedVer.major);
      } else {
        const macMatch = ua.match(/Mac OS X (\d+)[_.](\d+)/i);
        if (macMatch) {
          const major = Number.parseInt(macMatch[1], 10);
          // Browsers often freeze UA at 10_15_7 on modern macOS; avoid reporting frozen 10.15 as exact.
          if (major >= 11) osVersionCode = String(major);
        }
      }

      if (uadArch === "arm") arch = "arm64";
      else if (uadArch === "x86") arch = "x64";
      else arch = detectMacArchFromRenderer(p.gpuRenderer);
    } else if (uadPlatformLower === "chrome os" || /\bCrOS\b/i.test(ua)) {
      osFamily = "chromeos";
      if (uadArch === "arm" || /aarch64|armv/i.test(ua)) arch = "arm64";
      else if (uadArch === "x86" || /x86_64/i.test(ua)) arch = "x64";
    } else if (uadPlatformLower === "linux" || /Linux/i.test(ua) || /Linux/i.test(navPlatform)) {
      osFamily = "linux";
      if (uadArch === "arm" || /aarch64|arm64/i.test(ua)) arch = "arm64";
      else if (uadArch === "x86" || /x86_64|amd64/i.test(ua)) arch = "x64";
      else if (/i686|i386/i.test(ua)) arch = "x86";
    }

    // Determine VIMEK platform support category.
    let platformSupport = "unsupported_os";
    if (osFamily === "windows" && !isMobile) {
      const isLegacyWin =
        osVersionCode === "7" ||
        osVersionCode === "8" ||
        osVersionCode === "8.1" ||
        osVersionCode === "legacy";
      if (isLegacyWin) {
        platformSupport = "windows_legacy";
      } else if (arch === "x64") {
        platformSupport = "full_windows_x64";
      } else if (arch === "arm64") {
        platformSupport = "windows_arm64";
      } else if (arch === "x86") {
        platformSupport = "windows_x86";
      } else {
        platformSupport = "windows_unknown_arch";
      }
    } else if (osFamily === "macos") {
      const macMajor = osVersionCode !== null ? Number.parseInt(osVersionCode, 10) : null;
      const macTooOldForAi = Number.isFinite(macMajor) && macMajor < 14;
      if (arch === "x64") platformSupport = "macos_x64";
      else if (macTooOldForAi) platformSupport = "macos_legacy";
      else if (arch === "arm64") platformSupport = "macos_arm64";
      else platformSupport = "macos_unknown_arch";
    }

    const canRunAiOnPlatform =
      platformSupport === "full_windows_x64" ||
      platformSupport === "windows_arm64" ||
      platformSupport === "windows_unknown_arch" ||
      platformSupport === "macos_arm64" ||
      platformSupport === "macos_unknown_arch";

    // Automatically run the benchmark only on desktop platforms that can run VIMEK AI;
    // other platforms stop after Step 1 with an optional manual button to test CPU anyway.
    const autoRunBenchmark = canRunAiOnPlatform && !isMobile;

    const recommendedWorkerCount = Math.min(MODEL_THREADS, Math.max(1, cores || 2));

    const browserCapabilities = {
      worker: Boolean(p.hasWorker),
      wasm: Boolean(p.hasWebAssembly),
      wasmSimd: Boolean(p.hasWasmSimd),
    };

    return {
      osFamily,
      osVersionCode,
      arch,
      isMobile,
      cores,
      ramGb,
      ramCapped,
      platformSupport,
      canRunAiOnPlatform,
      autoRunBenchmark,
      recommendedWorkerCount,
      browserCapabilities,
    };
  }

  /**
   * Allocates reusable deterministic buffers for the simulated INT8 neural-network kernel.
   * Each worker gets an 8 MB quantized weight slab (32 MB across 4 workers) to exercise L2/L3/DRAM.
   */
  function createKernelState(seedOffset) {
    const weights = new Int8Array(SLAB_BYTES);
    let seed = (0x12345678 ^ ((seedOffset | 0) * 2654435761)) | 0;
    for (let i = 0; i < SLAB_BYTES; i++) {
      seed = (Math.imul(seed, 1664525) + 1013904223) | 0;
      weights[i] = seed >> 24;
    }

    const activations = new Int8Array(UNIT_SEQ_LEN * UNIT_D_IN);
    for (let i = 0; i < activations.length; i++) {
      activations[i] = ((i * 37 + (seedOffset | 0)) & 127) - 64;
    }

    const hidden = new Float32Array(UNIT_SEQ_LEN * UNIT_D_OUT);
    const attentionScores = new Float32Array(UNIT_SEQ_LEN * UNIT_SEQ_LEN);
    const seqTransitions = new Float32Array(30 * 30);
    for (let i = 0; i < seqTransitions.length; i++) {
      seqTransitions[i] = ((i * 17) % 100) * 0.01 - 0.5;
    }
    const seqEmissions = new Float32Array(24 * 30);
    for (let i = 0; i < seqEmissions.length; i++) {
      seqEmissions[i] = ((i * 13) % 100) * 0.02 - 1.0;
    }
    const seqPrev = new Float32Array(30);
    const seqCurr = new Float32Array(30);

    return {
      weights,
      activations,
      hidden,
      attentionScores,
      seqTransitions,
      seqEmissions,
      seqPrev,
      seqCurr,
    };
  }

  /**
   * Runs `unitCount` units of simulated quantized neural network (INT8 linear projections +
   * 4-head scaled dot-product attention softmax + a 30-state Viterbi decode).
   * Returns a deterministic checksum to prevent dead-code elimination.
   */
  function runWorkloadUnits(state, startUnit, unitCount) {
    const {
      weights,
      activations,
      hidden,
      attentionScores,
      seqTransitions,
      seqEmissions,
    } = state;
    let prev = state.seqPrev;
    let curr = state.seqCurr;
    const layerStride = UNIT_D_IN * UNIT_D_OUT;
    const maxWBase = SLAB_BYTES - layerStride;
    let checksum = 0;

    for (let u = 0; u < unitCount; u++) {
      const unitBase = (((startUnit + u) * 1048576) & (SLAB_BYTES - 1));

      // 1. INT8 quantized linear projections (streams across the 8 MB weight slab).
      for (let layer = 0; layer < UNIT_LAYERS; layer++) {
        const wBase = (unitBase + layer * layerStride) % maxWBase;
        for (let t = 0; t < UNIT_SEQ_LEN; t++) {
          const aOff = t * UNIT_D_IN;
          const outOff = t * UNIT_D_OUT;
          for (let o = 0; o < UNIT_D_OUT; o++) {
            const wOff = wBase + o * UNIT_D_IN;
            let acc = 0;
            for (let k = 0; k < UNIT_D_IN; k += 4) {
              acc =
                (acc +
                  activations[aOff + k] * weights[wOff + k] +
                  activations[aOff + k + 1] * weights[wOff + k + 1] +
                  activations[aOff + k + 2] * weights[wOff + k + 2] +
                  activations[aOff + k + 3] * weights[wOff + k + 3]) |
                0;
            }
            hidden[outOff + o] = acc * 0.0001;
          }
        }
        checksum += hidden[layer];
      }

      // 2. Multi-head scaled dot-product self-attention with softmax (4 heads x 16x16).
      const heads = 4;
      const headDim = UNIT_D_OUT / heads; // 32
      const invSqrtD = 1 / Math.sqrt(headDim);
      for (let h = 0; h < heads; h++) {
        const hOff = h * headDim;
        for (let i = 0; i < UNIT_SEQ_LEN; i++) {
          let maxScore = -1e9;
          const iOff = i * UNIT_D_OUT + hOff;
          for (let j = 0; j < UNIT_SEQ_LEN; j++) {
            let dot = 0;
            const jOff = j * UNIT_D_OUT + hOff;
            for (let k = 0; k < headDim; k++) {
              dot += hidden[iOff + k] * hidden[jOff + k];
            }
            const scaled = dot * invSqrtD;
            attentionScores[i * UNIT_SEQ_LEN + j] = scaled;
            if (scaled > maxScore) maxScore = scaled;
          }
          let expSum = 0;
          for (let j = 0; j < UNIT_SEQ_LEN; j++) {
            const idx = i * UNIT_SEQ_LEN + j;
            const e = Math.exp(attentionScores[idx] - maxScore);
            attentionScores[idx] = e;
            expSum += e;
          }
          checksum += attentionScores[i * UNIT_SEQ_LEN] / (expSum || 1);
        }
      }

      // 3. 30-state Viterbi decode step.
      for (let c = 0; c < 30; c++) prev[c] = seqEmissions[c];
      for (let step = 1; step < 24; step++) {
        const eOff = step * 30;
        for (let c = 0; c < 30; c++) {
          let best = -1e9;
          for (let p = 0; p < 30; p++) {
            const candidate = prev[p] + seqTransitions[p * 30 + c];
            if (candidate > best) best = candidate;
          }
          curr[c] = best + seqEmissions[eOff + c];
        }
        const swap = prev;
        prev = curr;
        curr = swap;
      }
      checksum += prev[0];
    }

    state.seqPrev = prev;
    state.seqCurr = curr;
    return checksum;
  }

  /**
   * Splits `totalUnits` evenly across `workerCount` workers while preserving exact total work.
   */
  function splitUnitsAcrossWorkers(totalUnits, workerCount) {
    const units = Math.floor(finiteNonNegative(totalUnits, 0));
    const rawCount = Number(workerCount);
    const count = Number.isFinite(rawCount) && rawCount >= 1 ? Math.floor(rawCount) : 1;
    const base = Math.floor(units / count);
    const rem = units % count;
    const plan = [];
    for (let i = 0; i < count; i++) {
      plan.push(base + (i < rem ? 1 : 0));
    }
    return plan;
  }

  /**
   * Evaluates raw benchmark timings + frame-jank measurements against the detected environment.
   * Returns calibrated native latency estimates, multitasking impact metrics, and overall verdict.
   */
  function evaluateBenchmark(env, rawMetrics) {
    const e = env && typeof env === "object" ? env : {};
    const m = rawMetrics && typeof rawMetrics === "object" ? rawMetrics : {};
    const workerMode = m.workerMode === "workers" ? "workers" : "main-thread-fallback";
    const workerCount = Math.max(
      1,
      Math.min(MODEL_THREADS, Math.round(finitePositive(m.workerCount, 1))),
    );

    const fallbackSingleMs = finitePositive(m.singleThreadBurstMs, 1);
    const parallelBurstMs = Math.max(1, finitePositive(m.parallelBurstMs, fallbackSingleMs));
    const parallelP95Ms = Math.max(parallelBurstMs, finitePositive(m.parallelP95Ms, parallelBurstMs));
    const singleThreadBurstMs = Math.max(1, finitePositive(m.singleThreadBurstMs, parallelBurstMs));
    const totalBurstOps = TOTAL_BURST_UNITS * UNIT_LINEAR_OPS;
    const singleThreadMops = Math.round(
      finitePositive(m.singleThreadMops, totalBurstOps / (singleThreadBurstMs / 1000) / 1e6),
    );
    const parallelMops = Math.round(
      finitePositive(m.parallelMops, totalBurstOps / (parallelBurstMs / 1000) / 1e6),
    );

    // Calibrate browser scalar JS burst time to native ONNX Runtime (INT8 MLAS AVX2/NEON).
    let archMultiplier = 0.65;
    if (e.platformSupport === "windows_arm64") {
      // VIMEK Windows x64 runs under Prism x64 emulation on Windows ARM64.
      archMultiplier = 0.95;
    } else if (e.browserCapabilities && !e.browserCapabilities.wasmSimd) {
      archMultiplier = 0.78;
    }

    // If we had to fall back to 1 thread on the main thread, conservatively estimate multi-thread
    // benefit only when hardwareConcurrency reports > 1 logical cores.
    let effectiveBurstMs = parallelBurstMs;
    if (workerMode === "main-thread-fallback" && e.cores && e.cores > 1) {
      const targetThreads = Math.min(MODEL_THREADS, e.cores);
      const conservativeScaling = 1 + (targetThreads - 1) * 0.65;
      effectiveBurstMs = parallelBurstMs / conservativeScaling;
    }

    const estimatedLatencyMs = Math.round(
      clamp(effectiveBurstMs * archMultiplier + BASE_NATIVE_OVERHEAD_MS, 15, 2500),
    );
    const estimatedP95LatencyMs = Math.round(
      clamp(
        (parallelP95Ms / parallelBurstMs) * effectiveBurstMs * archMultiplier + BASE_NATIVE_OVERHEAD_MS,
        estimatedLatencyMs,
        3500,
      ),
    );

    let realtimeTier = "slow";
    if (estimatedLatencyMs <= 90) realtimeTier = "excellent";
    else if (estimatedLatencyMs <= 165) realtimeTier = "good";
    else if (estimatedLatencyMs <= 320) realtimeTier = "borderline";

    // Multitasking / other-apps impact calculation.
    const envCores = normalizePositiveNumber(e.cores);
    const envRamGb = normalizePositiveNumber(e.ramGb);
    const usedThreads =
      workerMode === "workers"
        ? workerCount
        : Math.min(MODEL_THREADS, Math.max(1, envCores || 1));
    const effectiveCores = envCores ? Math.max(envCores, usedThreads) : usedThreads;
    const freeThreads = envCores !== null ? Math.max(0, envCores - usedThreads) : null;
    const burstDuty = Math.min(1, estimatedLatencyMs / TYPING_BURST_INTERVAL_MS);
    const estimatedActiveCpuPct = Math.round(
      clamp(burstDuty * (usedThreads / effectiveCores) * 100, 1, 100),
    );

    const hasFrameMetrics =
      workerMode === "workers" &&
      !m.tabWasHidden &&
      typeof m.baselineFrameMs === "number" &&
      Number.isFinite(m.baselineFrameMs) &&
      m.baselineFrameMs > 0 &&
      typeof m.loadedP95FrameMs === "number" &&
      Number.isFinite(m.loadedP95FrameMs) &&
      m.loadedP95FrameMs > 0 &&
      typeof m.droppedFrameRate === "number" &&
      Number.isFinite(m.droppedFrameRate) &&
      m.droppedFrameRate >= 0;

    const addedFrameDelayMs = hasFrameMetrics
      ? Math.max(0, Math.round((m.loadedP95FrameMs - m.baselineFrameMs) * 10) / 10)
      : null;
    const droppedFramePct = hasFrameMetrics
      ? Math.round(clamp(m.droppedFrameRate, 0, 1) * 100)
      : null;

    let ramTier = "unknown";
    if (envRamGb !== null) {
      if (envRamGb >= 8) ramTier = "comfortable";
      else if (envRamGb >= 4) ramTier = "moderate";
      else ramTier = "tight";
    }

    // Browser rAF timing is noisy on VRR / high-refresh displays and DOM updates, so only treat
    // severe UI freezes on low-core systems (<= 4 threads) as a multitasking penalty.
    const severeUiFreeze =
      hasFrameMetrics &&
      (envCores === null || envCores <= 4) &&
      addedFrameDelayMs >= 80 &&
      droppedFramePct >= 60;

    let impactTier = "high";
    if (ramTier === "tight" || severeUiFreeze) {
      impactTier = "high";
    } else if (
      estimatedActiveCpuPct <= 35 &&
      (envCores === null || envCores >= 4) &&
      ramTier !== "moderate"
    ) {
      impactTier = "low";
    } else if (estimatedActiveCpuPct <= 65) {
      impactTier = "moderate";
    }

    // Overall compatibility status combining platform + realtime AI + multitasking impact.
    const platformSupport = e.platformSupport || "unsupported_os";
    let overallStatus = "unsupported";
    if (
      platformSupport === "full_windows_x64" ||
      platformSupport === "windows_unknown_arch" ||
      platformSupport === "windows_arm64"
    ) {
      if (
        realtimeTier === "slow" ||
        impactTier === "high" ||
        ramTier === "tight"
      ) {
        overallStatus = "typing_only";
      } else if (
        platformSupport !== "windows_arm64" &&
        (realtimeTier === "excellent" || realtimeTier === "good") &&
        impactTier === "low"
      ) {
        overallStatus = "optimal";
      } else {
        overallStatus = "good_with_notes";
      }
    } else if (platformSupport === "windows_x86") {
      overallStatus = "typing_only";
    } else if (
      platformSupport === "macos_arm64" ||
      platformSupport === "macos_unknown_arch"
    ) {
      overallStatus =
        realtimeTier === "slow" || impactTier === "high" || ramTier === "tight"
          ? "typing_only"
          : "good_with_notes";
    } else if (platformSupport === "macos_x64" || platformSupport === "macos_legacy") {
      overallStatus = "typing_only";
    } else {
      overallStatus = "unsupported";
    }

    // Recommend the most fitting package/action.
    let recommendation = "none";
    if (platformSupport === "windows_x86") {
      recommendation = "windows_x86";
    } else if (
      platformSupport === "full_windows_x64" ||
      platformSupport === "windows_unknown_arch" ||
      platformSupport === "windows_arm64"
    ) {
      recommendation = overallStatus === "typing_only" ? "windows_x64_no_ai" : "windows_x64";
    } else if (
      platformSupport === "macos_arm64" ||
      platformSupport === "macos_x64" ||
      platformSupport === "macos_legacy" ||
      platformSupport === "macos_unknown_arch"
    ) {
      recommendation = "macos_source";
    }

    const stabilityRatio = Number((parallelP95Ms / parallelBurstMs).toFixed(2));
    const parallelSpeedup = Number((singleThreadBurstMs / parallelBurstMs).toFixed(2));

    const burstCount = Math.floor(finiteNonNegative(m.burstCount, 0));

    return {
      workerMode,
      workerCount: usedThreads,
      burstCount,
      singleThreadMops,
      parallelMops,
      parallelSpeedup,
      stabilityRatio,
      estimatedLatencyMs,
      estimatedP95LatencyMs,
      realtimeTier,
      freeThreads,
      estimatedActiveCpuPct,
      hasFrameMetrics,
      baselineFrameMs: hasFrameMetrics ? Math.round(m.baselineFrameMs * 10) / 10 : null,
      addedFrameDelayMs,
      droppedFramePct,
      ramTier,
      impactTier,
      overallStatus,
      recommendation,
      tabWasHidden: Boolean(m.tabWasHidden),
    };
  }

  /**
   * Computes a Step-1-only verdict when Step 2 is skipped (e.g. unsupported OS or Windows 32-bit).
   */
  function evaluateEnvironmentOnly(env) {
    const e = env && typeof env === "object" ? env : {};
    let overallStatus = "unsupported";
    let recommendation = "none";
    if (e.platformSupport === "windows_x86") {
      overallStatus = "typing_only";
      recommendation = "windows_x86";
    } else if (e.platformSupport === "macos_x64" || e.platformSupport === "macos_legacy") {
      overallStatus = "typing_only";
      recommendation = "macos_source";
    } else if (
      e.platformSupport === "macos_arm64" ||
      e.platformSupport === "macos_unknown_arch"
    ) {
      overallStatus = "good_with_notes";
      recommendation = "macos_source";
    }
    return { overallStatus, recommendation };
  }

  return {
    MODEL_THREADS,
    SLAB_BYTES,
    UNIT_LINEAR_OPS,
    TOTAL_BURST_UNITS,
    TYPING_BURST_INTERVAL_MS,
    clamp,
    median,
    percentile,
    detectWasmSimd,
    detectEnvironment,
    createKernelState,
    runWorkloadUnits,
    splitUnitsAcrossWorkers,
    evaluateBenchmark,
    evaluateEnvironmentOnly,
  };
});
