// Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Dedicated Web Worker for the VIMEK compatibility benchmark.
// Executes quantized INT8 linear projections, attention softmax, and a Viterbi decode
// off the main thread so the page can measure both throughput and UI responsiveness.
"use strict";

importScripts("./compat-core.js");

let kernelState = null;

self.addEventListener("message", (event) => {
  const data = event.data;
  if (!data || typeof data !== "object") return;

  try {
    if (data.type === "init") {
      const t0 = performance.now();
      kernelState = self.VimekCompat.createKernelState(data.workerId || 0);
      self.postMessage({
        type: "ready",
        id: data.id,
        workerId: data.workerId || 0,
        initMs: performance.now() - t0,
      });
      return;
    }

    if (data.type === "run") {
      if (!kernelState) {
        kernelState = self.VimekCompat.createKernelState(data.workerId || 0);
      }
      const startUnit = Number(data.startUnit) || 0;
      const units = Math.max(1, Math.floor(Number(data.units) || 1));
      const t0 = performance.now();
      const checksum = self.VimekCompat.runWorkloadUnits(kernelState, startUnit, units);
      const elapsedMs = performance.now() - t0;
      self.postMessage({
        type: "done",
        id: data.id,
        workerId: data.workerId || 0,
        elapsedMs,
        checksum,
      });
    }
  } catch (error) {
    self.postMessage({
      type: "error",
      id: data.id,
      workerId: data.workerId || 0,
      message: error && error.message ? String(error.message) : "Worker benchmark error",
    });
  }
});
