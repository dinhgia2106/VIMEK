// Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Browser UI controller and runner for the VIMEK compatibility & simulated AI benchmark.
(() => {
  "use strict";

  const compat = window.VimekCompat;
  const trigger = document.getElementById("compat-trigger");
  const panel = document.getElementById("compat-panel");
  const i18nEl = document.getElementById("compat-i18n");
  if (!compat || !trigger || !panel || !i18nEl) return;

  let i18n;
  try {
    i18n = JSON.parse(i18nEl.textContent || "{}");
  } catch {
    return;
  }

  // Reveal the hero button only when JavaScript is active (progressive enhancement).
  trigger.hidden = false;

  const els = {
    rerun: document.getElementById("compat-rerun"),
    stop: document.getElementById("compat-stop"),
    close: document.getElementById("compat-close"),
    runAnyway: document.getElementById("compat-run-anyway"),
    envBadge: document.getElementById("compat-env-badge"),
    specOs: document.getElementById("compat-spec-os"),
    specArch: document.getElementById("compat-spec-arch"),
    specCpu: document.getElementById("compat-spec-cpu"),
    specRam: document.getElementById("compat-spec-ram"),
    envNote: document.getElementById("compat-env-note"),
    benchBadge: document.getElementById("compat-bench-badge"),
    progressWrap: document.getElementById("compat-progress-wrap"),
    progressBar: document.getElementById("compat-progress-bar"),
    progressFill: document.getElementById("compat-progress-fill"),
    progressLabel: document.getElementById("compat-progress-label"),
    skippedWrap: document.getElementById("compat-skipped"),
    skippedNote: document.getElementById("compat-skipped-note"),
    metricsWrap: document.getElementById("compat-metrics"),
    realtimeBadge: document.getElementById("compat-realtime-badge"),
    realtimePrimary: document.getElementById("compat-realtime-primary"),
    realtimeDetails: document.getElementById("compat-realtime-details"),
    impactBadge: document.getElementById("compat-impact-badge"),
    impactPrimary: document.getElementById("compat-impact-primary"),
    impactDetails: document.getElementById("compat-impact-details"),
    verdictWrap: document.getElementById("compat-verdict"),
    verdictBadge: document.getElementById("compat-verdict-badge"),
    verdictTitle: document.getElementById("compat-verdict-title"),
    verdictBody: document.getElementById("compat-verdict-body"),
    verdictCta: document.getElementById("compat-verdict-cta"),
  };

  const MACOS_DOCS_URL = "https://github.com/dinhgia2106/VIMEK/blob/main/docs/macos.md";
  const WARMUP_UNITS = 6;
  const SINGLE_THREAD_UNITS = 16;
  const SINGLE_THREAD_ROUNDS = 3;
  const MAX_PARALLEL_BURSTS = 8;
  const MIN_PARALLEL_BURSTS = 3;
  const MAX_PARALLEL_ELAPSED_MS = 2600;
  const INTER_BURST_PAUSE_MS = 30;
  const WORKER_TIMEOUT_MS = 8000;
  const BASELINE_TIMEOUT_MS = 700;

  let activeRunId = 0;
  let isRunning = false;
  let activeWorkers = [];
  let activeRafId = 0;
  let activeVisHandler = null;
  const activeCancelHooks = new Set();
  let lastEnv = null;

  function format(template, vars) {
    return String(template || "").replace(/\{([a-zA-Z0-9_]+)\}/g, (_, key) =>
      vars && key in vars ? String(vars[key]) : "",
    );
  }

  function formatNumber(n) {
    const lang = document.documentElement.lang === "en" ? "en-US" : "vi-VN";
    try {
      return new Intl.NumberFormat(lang).format(n);
    } catch {
      return String(n);
    }
  }

  function setBadge(el, text, tone) {
    if (!el) return;
    el.textContent = text;
    el.dataset.tone = tone || "neutral";
  }

  function setProgress(pct, label) {
    const clamped = Math.round(compat.clamp(pct, 0, 100));
    els.progressWrap.hidden = false;
    els.progressBar.setAttribute("aria-valuenow", String(clamped));
    els.progressFill.style.width = `${clamped}%`;
    if (label !== undefined) els.progressLabel.textContent = label;
  }

  function setListItems(listEl, items) {
    listEl.replaceChildren(
      ...items.map((text) => {
        const li = document.createElement("li");
        li.textContent = text;
        return li;
      }),
    );
  }

  function wait(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }

  function focusElement(el) {
    if (el && !el.hidden && typeof el.focus === "function") {
      el.focus();
    }
  }

  function terminateWorkerList(workers) {
    for (const worker of workers) {
      try {
        worker.terminate();
      } catch {
        /* Ignore worker termination errors. */
      }
    }
  }

  function cleanupRunResources() {
    const hooks = Array.from(activeCancelHooks);
    activeCancelHooks.clear();
    for (const hook of hooks) {
      try {
        hook();
      } catch {
        /* Ignore cancel hook errors. */
      }
    }
    terminateWorkerList(activeWorkers);
    activeWorkers = [];
    if (activeRafId) {
      cancelAnimationFrame(activeRafId);
      activeRafId = 0;
    }
    if (activeVisHandler) {
      document.removeEventListener("visibilitychange", activeVisHandler);
      activeVisHandler = null;
    }
  }

  function cancelActiveRun() {
    activeRunId += 1;
    isRunning = false;
    cleanupRunResources();
    els.stop.hidden = true;
    els.rerun.hidden = false;
  }

  function detectMacGpuRenderer() {
    try {
      const canvas = document.createElement("canvas");
      const gl = canvas.getContext("webgl") || canvas.getContext("experimental-webgl");
      if (!gl) return null;
      const ext = gl.getExtension("WEBGL_debug_renderer_info");
      const renderer = ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
      const loseCtx = gl.getExtension("WEBGL_lose_context");
      if (loseCtx) loseCtx.loseContext();
      return typeof renderer === "string" ? renderer : null;
    } catch {
      return null;
    }
  }

  async function collectBrowserProbe() {
    let userAgentData = null;
    if (navigator.userAgentData) {
      userAgentData = {
        platform: navigator.userAgentData.platform || "",
        mobile: Boolean(navigator.userAgentData.mobile),
      };
      if (typeof navigator.userAgentData.getHighEntropyValues === "function") {
        try {
          const high = await Promise.race([
            navigator.userAgentData.getHighEntropyValues([
              "platform",
              "platformVersion",
              "architecture",
              "bitness",
              "wow64",
              "mobile",
            ]),
            wait(1200).then(() => null),
          ]);
          if (high && typeof high === "object") {
            userAgentData = { ...userAgentData, ...high };
          }
        } catch {
          /* Fall back to low-entropy hints and userAgent string. */
        }
      }
    }

    const baseProbe = {
      userAgent: navigator.userAgent || "",
      platform: navigator.platform || "",
      maxTouchPoints: navigator.maxTouchPoints || 0,
      userAgentData,
      hardwareConcurrency:
        typeof navigator.hardwareConcurrency === "number" ? navigator.hardwareConcurrency : null,
      deviceMemory: typeof navigator.deviceMemory === "number" ? navigator.deviceMemory : null,
      gpuRenderer: null,
      hasWorker: typeof Worker === "function",
      hasWebAssembly: typeof WebAssembly === "object",
      hasWasmSimd: compat.detectWasmSimd(),
    };

    // Only inspect WebGL renderer lazily on macOS when the browser hides Apple Silicon vs Intel.
    const prelim = compat.detectEnvironment(baseProbe);
    if (prelim.osFamily === "macos" && prelim.arch === "unknown") {
      baseProbe.gpuRenderer = detectMacGpuRenderer();
    }

    return baseProbe;
  }

  function resolveOsName(env) {
    const names = i18n.osNames || {};
    if (env.osFamily === "windows") {
      if (env.osVersionCode === "11") return names.windows_11;
      if (env.osVersionCode === "10") return names.windows_10;
      if (env.osVersionCode === "10-11") return names.windows_10_11;
      if (env.osVersionCode === "8.1") return names.windows_8_1;
      if (env.osVersionCode === "8") return names.windows_8;
      if (env.osVersionCode === "7") return names.windows_7;
      if (env.osVersionCode === "legacy") return names.windows_legacy;
      return names.windows_unknown;
    }
    if (env.osFamily === "macos") {
      return env.osVersionCode
        ? format(names.macos_version, { version: env.osVersionCode })
        : names.macos;
    }
    if (env.osFamily in names) return names[env.osFamily];
    return names.unknown || "Unknown";
  }

  function resolveArchName(env) {
    const names = i18n.archNames || {};
    if (env.osFamily === "macos") {
      if (env.arch === "arm64") return names.arm64_mac;
      if (env.arch === "x64") return names.x64_mac;
    }
    return names[env.arch] || names.unknown || "Unknown";
  }

  function renderEnvironment(env) {
    els.specOs.textContent = resolveOsName(env);
    els.specArch.textContent = resolveArchName(env);
    els.specCpu.textContent =
      env.cores !== null ? format(i18n.cpuValue, { cores: env.cores }) : i18n.cpuUnknown;

    if (env.ramGb !== null) {
      els.specRam.textContent = env.ramCapped
        ? format(i18n.ramCappedValue, { ram: env.ramGb })
        : format(i18n.ramValue, { ram: env.ramGb });
    } else {
      els.specRam.textContent = i18n.ramUnknown;
    }

    const note = (i18n.platformNotes && i18n.platformNotes[env.platformSupport]) || "";
    els.envNote.textContent = note;

    if (env.platformSupport === "full_windows_x64") {
      setBadge(els.envBadge, i18n.status.pass, "ok");
    } else if (
      env.platformSupport === "windows_unknown_arch" ||
      env.platformSupport === "windows_arm64" ||
      env.platformSupport === "windows_x86" ||
      env.platformSupport === "macos_arm64" ||
      env.platformSupport === "macos_x64" ||
      env.platformSupport === "macos_legacy" ||
      env.platformSupport === "macos_unknown_arch"
    ) {
      setBadge(els.envBadge, i18n.status.warn, "warn");
    } else {
      setBadge(els.envBadge, i18n.status.fail, "bad");
    }
  }

  function findDownloadHref(kind) {
    const link = document.querySelector(`[data-download="${kind}"]`);
    return link && link.getAttribute("href") ? link.getAttribute("href") : "#download";
  }

  function selectVerdictKey(env, overallStatus) {
    if (env.platformSupport === "windows_legacy") return "unsupported_legacy_win";
    if (env.platformSupport === "unsupported_os") return "unsupported_os";
    if (env.platformSupport === "windows_x86") return "typing_only_x86";
    if (env.platformSupport === "macos_x64") return "typing_only_macos_intel";
    if (env.platformSupport === "macos_legacy") return "typing_only_macos_legacy";

    if (overallStatus === "optimal") return "optimal";
    if (overallStatus === "good_with_notes") {
      if (env.platformSupport === "windows_arm64") return "good_with_notes_arm64";
      if (env.platformSupport === "macos_arm64" || env.platformSupport === "macos_unknown_arch") {
        return "good_with_notes_macos";
      }
      return "good_with_notes_win";
    }
    if (overallStatus === "typing_only") return "typing_only_perf";
    return "unsupported_os";
  }

  function renderVerdict(env, overallStatus, recommendation) {
    const key = selectVerdictKey(env, overallStatus);
    const copy = (i18n.verdicts && i18n.verdicts[key]) || i18n.verdicts.unsupported_os;
    const tone =
      overallStatus === "optimal"
        ? "ok"
        : overallStatus === "good_with_notes" || overallStatus === "typing_only"
          ? "warn"
          : "bad";

    els.verdictWrap.dataset.tone = tone;
    setBadge(els.verdictBadge, copy.badge, tone);
    els.verdictTitle.textContent = copy.title;
    els.verdictBody.textContent = copy.body;

    const ctaText = (i18n.cta && i18n.cta[recommendation]) || i18n.cta.none;
    els.verdictCta.textContent = ctaText;
    if (recommendation === "windows_x64" || recommendation === "windows_x64_no_ai") {
      els.verdictCta.setAttribute("href", findDownloadHref("windows-x64"));
      els.verdictCta.classList.add("primary");
    } else if (recommendation === "windows_x86") {
      els.verdictCta.setAttribute("href", findDownloadHref("windows-x86"));
      els.verdictCta.classList.add("primary");
    } else if (recommendation === "macos_source") {
      els.verdictCta.setAttribute("href", MACOS_DOCS_URL);
      els.verdictCta.classList.remove("primary");
    } else {
      els.verdictCta.setAttribute("href", "#download");
      els.verdictCta.classList.remove("primary");
    }

    els.verdictWrap.hidden = false;
  }

  function renderBenchmarkResult(env, result) {
    const rtTone =
      result.realtimeTier === "excellent" || result.realtimeTier === "good"
        ? "ok"
        : result.realtimeTier === "borderline"
          ? "warn"
          : "bad";
    setBadge(els.realtimeBadge, i18n.realtimeTiers[result.realtimeTier], rtTone);
    els.realtimePrimary.textContent = format(i18n.metrics.latencyPrimary, {
      ms: result.estimatedLatencyMs,
    });

    const rtItems = [
      format(i18n.metrics.latencyDetail, { p95: result.estimatedP95LatencyMs }),
      result.workerMode === "workers"
        ? format(i18n.metrics.throughputDetail, {
            mops: formatNumber(result.parallelMops),
            workers: result.workerCount,
            speedup: result.parallelSpeedup.toFixed(1),
          })
        : format(i18n.metrics.throughputFallbackDetail, {
            mops: formatNumber(result.singleThreadMops),
          }),
    ];
    setListItems(els.realtimeDetails, rtItems);

    const impTone =
      result.impactTier === "low" ? "ok" : result.impactTier === "moderate" ? "warn" : "bad";
    setBadge(els.impactBadge, i18n.impactTiers[result.impactTier], impTone);
    els.impactPrimary.textContent = format(i18n.metrics.cpuPrimary, {
      cpu: result.estimatedActiveCpuPct,
    });

    const impItems = [];
    if (env.cores !== null && result.freeThreads !== null) {
      impItems.push(
        format(i18n.metrics.coresDetail, {
          free: result.freeThreads,
          total: env.cores,
          workers: result.workerCount,
        }),
      );
    } else {
      impItems.push(format(i18n.metrics.coresUnknownDetail, { workers: result.workerCount }));
    }

    if (result.tabWasHidden) {
      impItems.push(i18n.metrics.frameHiddenDetail);
    } else if (result.hasFrameMetrics) {
      impItems.push(
        format(i18n.metrics.frameSmoothDetail, {
          dropped: result.droppedFramePct,
          delay: result.addedFrameDelayMs.toFixed(1),
        }),
      );
    } else {
      impItems.push(i18n.metrics.frameUnavailableDetail);
    }

    if (result.ramTier === "comfortable") impItems.push(i18n.metrics.ramComfortable);
    else if (result.ramTier === "moderate") impItems.push(i18n.metrics.ramModerate);
    else if (result.ramTier === "tight") impItems.push(i18n.metrics.ramTight);
    else impItems.push(i18n.metrics.ramUnknown);

    setListItems(els.impactDetails, impItems);

    els.progressWrap.hidden = true;
    els.skippedWrap.hidden = true;
    els.metricsWrap.hidden = false;
    setBadge(els.benchBadge, i18n.status.done, rtTone === "bad" || impTone === "bad" ? "bad" : rtTone === "warn" || impTone === "warn" ? "warn" : "ok");

    renderVerdict(env, result.overallStatus, result.recommendation);
  }

  function postWorkerJob(worker, message) {
    return new Promise((resolve, reject) => {
      let settled = false;
      const timer = setTimeout(() => {
        if (settled) return;
        settled = true;
        cleanup();
        reject(new Error("Worker timed out"));
      }, WORKER_TIMEOUT_MS);

      function onCancel() {
        if (settled) return;
        settled = true;
        cleanup();
        reject(new Error("Run cancelled"));
      }

      function cleanup() {
        clearTimeout(timer);
        activeCancelHooks.delete(onCancel);
        worker.removeEventListener("message", onMessage);
        worker.removeEventListener("error", onError);
      }

      function onMessage(event) {
        const data = event.data;
        if (!data || data.id !== message.id) return;
        settled = true;
        cleanup();
        if (data.type === "error") reject(new Error(data.message || "Worker failed"));
        else resolve(data);
      }

      function onError(event) {
        if (settled) return;
        settled = true;
        cleanup();
        reject(new Error((event && event.message) || "Worker error"));
      }

      activeCancelHooks.add(onCancel);
      worker.addEventListener("message", onMessage);
      worker.addEventListener("error", onError);
      worker.postMessage(message);
    });
  }

  async function spawnWorkers(workerSrc, count, runId) {
    if (runId !== activeRunId) return null;
    const resolvedUrl = new URL(workerSrc, location.href).href;
    const workers = [];
    try {
      for (let i = 0; i < count; i++) {
        if (runId !== activeRunId) {
          terminateWorkerList(workers);
          return null;
        }
        const worker = new Worker(resolvedUrl);
        workers.push(worker);
      }
      activeWorkers = workers;
      await Promise.all(
        workers.map((worker, idx) =>
          postWorkerJob(worker, { type: "init", id: `init-${runId}-${idx}`, workerId: idx }),
        ),
      );
      if (runId !== activeRunId) {
        terminateWorkerList(workers);
        if (activeWorkers === workers) activeWorkers = [];
        return null;
      }
      return workers;
    } catch {
      terminateWorkerList(workers);
      if (activeWorkers === workers) activeWorkers = [];
      return null;
    }
  }

  function measureIdleFrameBaseline(runId) {
    return new Promise((resolve) => {
      if (typeof requestAnimationFrame !== "function" || document.hidden || runId !== activeRunId) {
        resolve(null);
        return;
      }
      const deltas = [];
      let prev = 0;
      let settled = false;
      const start = performance.now();

      function finish(value) {
        if (settled) return;
        settled = true;
        clearTimeout(deadline);
        activeCancelHooks.delete(onCancel);
        document.removeEventListener("visibilitychange", onVisibility);
        if (activeRafId) {
          cancelAnimationFrame(activeRafId);
          activeRafId = 0;
        }
        resolve(value);
      }

      function onCancel() {
        finish(null);
      }

      function onVisibility() {
        if (document.hidden) finish(null);
      }

      const deadline = setTimeout(() => {
        finish(deltas.length >= 6 ? compat.median(deltas) : null);
      }, BASELINE_TIMEOUT_MS);

      activeCancelHooks.add(onCancel);
      document.addEventListener("visibilitychange", onVisibility);

      const step = (now) => {
        if (settled || runId !== activeRunId) {
          finish(null);
          return;
        }
        if (prev > 0) {
          const dt = now - prev;
          if (dt > 1 && dt < 200) deltas.push(dt);
        }
        prev = now;
        const elapsed = now - start;
        if ((deltas.length >= 16 && elapsed >= 300) || elapsed >= 550) {
          finish(deltas.length >= 6 ? compat.median(deltas) : null);
          return;
        }
        activeRafId = requestAnimationFrame(step);
      };
      activeRafId = requestAnimationFrame(step);
    });
  }

  function startFrameMonitor(runId) {
    const deltas = [];
    let prev = 0;
    let running = typeof requestAnimationFrame === "function";
    const tick = (now) => {
      if (!running || runId !== activeRunId) return;
      if (prev > 0) {
        const dt = now - prev;
        if (dt > 0.5 && dt < 1000) deltas.push(dt);
      }
      prev = now;
      activeRafId = requestAnimationFrame(tick);
    };
    if (running) activeRafId = requestAnimationFrame(tick);

    return {
      stop() {
        running = false;
        if (activeRafId) {
          cancelAnimationFrame(activeRafId);
          activeRafId = 0;
        }
        return deltas;
      },
    };
  }

  async function runMainThreadFallback(env, runId) {
    const state = compat.createKernelState(0);
    compat.runWorkloadUnits(state, 0, WARMUP_UNITS);
    await wait(16);
    if (runId !== activeRunId) return null;

    const totalRounds = 4;
    const roundTimes = [];
    for (let r = 0; r < totalRounds; r++) {
      if (runId !== activeRunId) return null;
      setProgress(
        25 + Math.round(((r + 1) / totalRounds) * 70),
        format(i18n.progress.fallbackRun, { done: r + 1, total: totalRounds }),
      );
      await wait(16);
      if (runId !== activeRunId) return null;

      // Run 64 units split into 4 yielded slices so the browser tab remains interactive.
      let elapsed = 0;
      for (let s = 0; s < 4; s++) {
        const t0 = performance.now();
        compat.runWorkloadUnits(state, r * 64 + s * 16, 16);
        elapsed += performance.now() - t0;
        await wait(0);
        if (runId !== activeRunId) return null;
      }
      roundTimes.push(elapsed);
    }

    const burstMs = compat.median(roundTimes);
    const p95Ms = compat.percentile(roundTimes, 0.95);
    return {
      workerMode: "main-thread-fallback",
      workerCount: 1,
      burstCount: roundTimes.length,
      singleThreadBurstMs: burstMs,
      parallelBurstMs: burstMs,
      parallelP95Ms: p95Ms,
      baselineFrameMs: null,
      loadedFrameMs: null,
      loadedP95FrameMs: null,
      droppedFrameRate: null,
      tabWasHidden: document.hidden,
    };
  }

  async function runStage2Benchmark(env, runId) {
    els.skippedWrap.hidden = true;
    els.metricsWrap.hidden = true;
    els.verdictWrap.hidden = true;
    setBadge(els.benchBadge, i18n.status.running, "neutral");

    let tabWasHidden = Boolean(document.hidden);
    activeVisHandler = () => {
      if (document.hidden) tabWasHidden = true;
    };
    document.addEventListener("visibilitychange", activeVisHandler);

    const workerCount = env.recommendedWorkerCount;
    const workerSrc = panel.dataset.workerSrc || "compat-worker.js";
    const slabMb = Math.round((workerCount * compat.SLAB_BYTES) / (1024 * 1024));

    setProgress(8, format(i18n.progress.initWorkers, { workers: workerCount, mb: slabMb }));
    const workers = env.browserCapabilities.worker
      ? await spawnWorkers(workerSrc, workerCount, runId)
      : null;
    if (runId !== activeRunId) return;

    let rawMetrics;
    if (!workers) {
      rawMetrics = await runMainThreadFallback(env, runId);
      if (runId !== activeRunId || !rawMetrics) return;
    } else {
      // Warmup all workers so JS engine JIT compiles hot TypedArray loops before timing.
      await Promise.all(
        workers.map((worker, idx) =>
          postWorkerJob(worker, {
            type: "run",
            id: `warm-${runId}-${idx}`,
            workerId: idx,
            startUnit: idx * 7,
            units: WARMUP_UNITS,
          }),
        ),
      );
      if (runId !== activeRunId) return;

      // Stage 2A: Single-thread throughput on worker 0.
      setProgress(24, i18n.progress.singleThread);
      const singleTimes = [];
      const singleScale = compat.TOTAL_BURST_UNITS / SINGLE_THREAD_UNITS;
      for (let r = 0; r < SINGLE_THREAD_ROUNDS; r++) {
        const reply = await postWorkerJob(workers[0], {
          type: "run",
          id: `st-${runId}-${r}`,
          workerId: 0,
          startUnit: 100 + r * SINGLE_THREAD_UNITS,
          units: SINGLE_THREAD_UNITS,
        });
        if (runId !== activeRunId) return;
        singleTimes.push(reply.elapsedMs * singleScale);
      }
      const singleThreadBurstMs = compat.median(singleTimes);

      // Stage 2B: Idle display baseline frame rate.
      setProgress(38, i18n.progress.baselineFrames);
      const baselineFrameMs = await measureIdleFrameBaseline(runId);
      if (runId !== activeRunId) return;

      // Stage 2C: Parallel multi-worker AI bursts while tracking main-thread UI smoothness.
      const unitPlan = compat.splitUnitsAcrossWorkers(compat.TOTAL_BURST_UNITS, workers.length);
      const burstTimes = [];
      const monitor = startFrameMonitor(runId);
      const parallelStart = performance.now();

      for (let b = 0; b < MAX_PARALLEL_BURSTS; b++) {
        if (runId !== activeRunId) {
          monitor.stop();
          return;
        }
        const pct = 42 + Math.round(((b + 1) / MAX_PARALLEL_BURSTS) * 54);
        setProgress(
          pct,
          format(i18n.progress.parallelBurst, {
            workers: workers.length,
            done: b + 1,
            total: MAX_PARALLEL_BURSTS,
          }),
        );

        const t0 = performance.now();
        await Promise.all(
          workers.map((worker, idx) =>
            postWorkerJob(worker, {
              type: "run",
              id: `par-${runId}-${b}-${idx}`,
              workerId: idx,
              startUnit: 300 + b * 64 + idx * 17,
              units: unitPlan[idx],
            }),
          ),
        );
        const burstWallMs = performance.now() - t0;
        if (runId !== activeRunId) {
          monitor.stop();
          return;
        }
        burstTimes.push(burstWallMs);

        // Adaptive cap so slow CPUs finish within ~3 seconds instead of hanging.
        if (
          burstTimes.length >= MIN_PARALLEL_BURSTS &&
          performance.now() - parallelStart >= MAX_PARALLEL_ELAPSED_MS
        ) {
          break;
        }
        await wait(INTER_BURST_PAUSE_MS);
      }

      const loadedDeltas = monitor.stop();
      if (runId !== activeRunId) return;

      let droppedFrameRate = null;
      let loadedFrameMs = null;
      let loadedP95FrameMs = null;
      if (baselineFrameMs && loadedDeltas.length >= 8) {
        const jankThreshold = Math.max(baselineFrameMs * 1.5, baselineFrameMs + 8);
        const dropped = loadedDeltas.filter((dt) => dt > jankThreshold).length;
        droppedFrameRate = dropped / loadedDeltas.length;
        loadedFrameMs = compat.median(loadedDeltas);
        loadedP95FrameMs = compat.percentile(loadedDeltas, 0.95);
      }

      rawMetrics = {
        workerMode: "workers",
        workerCount: workers.length,
        burstCount: burstTimes.length,
        singleThreadBurstMs,
        parallelBurstMs: compat.median(burstTimes),
        parallelP95Ms: compat.percentile(burstTimes, 0.95),
        baselineFrameMs,
        loadedFrameMs,
        loadedP95FrameMs,
        droppedFrameRate,
        tabWasHidden,
      };
    }

    cleanupRunResources();
    setProgress(100, i18n.status.done);
    const result = compat.evaluateBenchmark(env, rawMetrics);
    renderBenchmarkResult(env, result);
  }

  async function startFullCheck({ forceBenchmark = false, envOnly = false } = {}) {
    const wasFocusOnRerun = document.activeElement === els.rerun;
    cancelActiveRun();
    const runId = activeRunId;
    isRunning = true;
    lastEnv = null;

    panel.hidden = false;
    trigger.setAttribute("aria-expanded", "true");
    els.rerun.hidden = true;
    els.stop.hidden = false;
    els.runAnyway.hidden = false;
    els.skippedWrap.hidden = true;
    els.metricsWrap.hidden = true;
    els.verdictWrap.hidden = true;
    if (wasFocusOnRerun) focusElement(els.stop);

    setBadge(els.envBadge, i18n.status.checking, "neutral");
    setBadge(els.benchBadge, i18n.status.waiting, "neutral");
    setProgress(4, i18n.progress.step1);

    try {
      const probe = await collectBrowserProbe();
      if (runId !== activeRunId) return;
      const env = compat.detectEnvironment(probe);
      lastEnv = env;
      renderEnvironment(env);

      if (envOnly || (!forceBenchmark && !env.autoRunBenchmark)) {
        els.progressWrap.hidden = true;
        els.skippedNote.textContent =
          envOnly && env.autoRunBenchmark ? i18n.readyNote || i18n.skippedNote : i18n.skippedNote;
        els.skippedWrap.hidden = false;
        setBadge(
          els.benchBadge,
          envOnly && env.autoRunBenchmark ? i18n.status.waiting : i18n.status.skipped,
          "neutral",
        );
        if (!env.autoRunBenchmark) {
          const envOnlyVerdict = compat.evaluateEnvironmentOnly(env);
          renderVerdict(env, envOnlyVerdict.overallStatus, envOnlyVerdict.recommendation);
        }
        return;
      }

      // Brief beat so users clearly perceive Step 1 finishing before Step 2 begins.
      await wait(220);
      if (runId !== activeRunId) return;

      await runStage2Benchmark(env, runId);
      if (runId !== activeRunId) return;
    } catch {
      if (runId !== activeRunId) return;
      cleanupRunResources();
      els.progressWrap.hidden = true;
      setBadge(els.benchBadge, i18n.status.error, "bad");
      els.skippedNote.textContent = i18n.errorRun;
      els.skippedWrap.hidden = false;
    } finally {
      if (runId === activeRunId) {
        const wasFocusOnStop = document.activeElement === els.stop;
        isRunning = false;
        els.stop.hidden = true;
        els.rerun.hidden = false;
        if (wasFocusOnStop) focusElement(els.rerun);
      }
    }
  }

  trigger.addEventListener("click", () => {
    if (!panel.hidden && isRunning) {
      panel.scrollIntoView({ behavior: "smooth", block: "nearest" });
      return;
    }
    if (panel.hidden || !lastEnv) {
      panel.hidden = false;
      trigger.setAttribute("aria-expanded", "true");
      panel.scrollIntoView({ behavior: "smooth", block: "nearest" });
      startFullCheck();
    } else {
      panel.scrollIntoView({ behavior: "smooth", block: "nearest" });
    }
  });

  els.rerun.addEventListener("click", () => {
    startFullCheck();
  });

  els.runAnyway.addEventListener("click", async () => {
    if (!lastEnv) {
      startFullCheck({ forceBenchmark: true });
      return;
    }
    const wasFocusOnRunAnyway = document.activeElement === els.runAnyway;
    cancelActiveRun();
    const runId = activeRunId;
    isRunning = true;
    els.rerun.hidden = true;
    els.stop.hidden = false;
    if (wasFocusOnRunAnyway) focusElement(els.stop);
    try {
      await runStage2Benchmark(lastEnv, runId);
    } catch {
      if (runId !== activeRunId) return;
      cleanupRunResources();
      els.progressWrap.hidden = true;
      setBadge(els.benchBadge, i18n.status.error, "bad");
      els.skippedNote.textContent = i18n.errorRun;
      els.skippedWrap.hidden = false;
    } finally {
      if (runId === activeRunId) {
        const wasFocusOnStop = document.activeElement === els.stop;
        isRunning = false;
        els.stop.hidden = true;
        els.rerun.hidden = false;
        if (wasFocusOnStop) focusElement(els.rerun);
      }
    }
  });

  els.stop.addEventListener("click", () => {
    const stoppedDuringStep1 = !lastEnv;
    cancelActiveRun();
    els.progressWrap.hidden = true;
    const stoppedLabel = i18n.status.stopped || i18n.status.skipped;
    if (stoppedDuringStep1) {
      setBadge(els.envBadge, stoppedLabel, "neutral");
    }
    setBadge(els.benchBadge, stoppedLabel, "neutral");
    els.skippedNote.textContent = i18n.stoppedNote || i18n.skippedNote;
    els.runAnyway.hidden = stoppedDuringStep1;
    els.skippedWrap.hidden = false;
    focusElement(els.rerun);
  });

  els.close.addEventListener("click", () => {
    cancelActiveRun();
    panel.hidden = true;
    trigger.setAttribute("aria-expanded", "false");
    focusElement(trigger);
  });

  window.addEventListener("pagehide", cleanupRunResources);

  if (location.hash === "#compat" || location.hash === "#compat-panel") {
    panel.hidden = false;
    trigger.setAttribute("aria-expanded", "true");
    // Open Step 1 without auto-running CPU load on hash navigation.
    startFullCheck({ envOnly: true });
  }
})();
