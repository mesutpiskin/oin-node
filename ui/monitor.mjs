// Integrate adjacent, visible on-battery samples only. Never bridge a sleep gap.
export function energyMeter() {
  let previous,
    wh = 0;
  return (watts, now) => {
    if (!Number.isFinite(watts) || watts <= 0) {
      previous = null;
      return null;
    }
    if (previous) {
      const ms = now - previous.now;
      if (ms > 0 && ms <= 6000) wh += ((previous.watts + watts) * ms) / 7200000;
    }
    previous = { watts, now };
    return wh;
  };
}

export function describeMetrics(data, energy) {
  if (!data) return "";
  const gpu = data.gpuPercent == null ? "—" : data.gpuPercent + "%";
  const gib = (n) => (n / 2 ** 30).toFixed(1);
  const ram =
    data.availableBytes != null && data.physicalBytes
      ? gib(data.availableBytes) + " / " + gib(data.physicalBytes) + " GiB"
      : "—";
  const battery =
    energy == null
      ? "—"
      : data.batteryWatts.toFixed(1) + " W · " + energy.toFixed(3) + " Wh";
  return [
    "Mac GPU " + gpu,
    "RAM available ≈ " + ram,
    "Thermal " + (data.thermal ?? "—"),
    "Battery draw " + battery,
  ].join("\n");
}

export function monitor(bridge, display) {
  const meter = energyMeter();
  let timer,
    busy = false;
  async function poll() {
    clearTimeout(timer);
    if (document.hidden) {
      meter(null);
      display("");
      return;
    }
    if (busy) return;
    busy = true;
    try {
      const data = await bridge.core.invoke("system_metrics");
      if (!document.hidden)
        display(
          describeMetrics(data, meter(data.batteryWatts, performance.now())),
        );
    } catch {
      meter(null);
      display("Mac metrics unavailable");
    } finally {
      busy = false;
      if (!document.hidden) timer = setTimeout(poll, 3000);
    }
  }
  document.addEventListener("visibilitychange", poll);
  poll();
}
