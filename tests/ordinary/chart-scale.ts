export interface Point {
  x: number;
  y: number | null;
}

export interface Chart {
  ticks: number[];
  path: string;
}

function niceStep(rough: number): number {
  const magnitude = 10 ** Math.floor(Math.log10(rough));
  const factor = [1, 2, 5, 10].find((f) => f * magnitude >= rough) ?? 10;
  return factor * magnitude;
}

export function niceTicks(min: number, max: number, count = 5): number[] {
  if (min === max) {
    min -= 1;
    max += 1;
  }
  const step = niceStep((max - min) / Math.max(count - 1, 1));
  const first = Math.floor(min / step);
  const last = Math.ceil(max / step);
  const decimals = Math.max(0, -Math.floor(Math.log10(step)));
  return Array.from({ length: last - first + 1 }, (_, i) =>
    Number(((first + i) * step).toFixed(decimals)),
  );
}

export function scaleLinear(
  [d0, d1]: readonly [number, number],
  [r0, r1]: readonly [number, number],
): (value: number) => number {
  return (value) => (d1 === d0 ? (r0 + r1) / 2 : r0 + ((value - d0) / (d1 - d0)) * (r1 - r0));
}

export function lineChart(points: readonly Point[], width: number, height: number): Chart {
  const ys = points.flatMap((p) => (p.y === null ? [] : [p.y]));
  if (ys.length === 0) return { ticks: [], path: "" };

  const ticks = niceTicks(Math.min(...ys), Math.max(...ys));
  const xs = points.map((p) => p.x);
  const toX = scaleLinear([Math.min(...xs), Math.max(...xs)], [0, width]);
  const toY = scaleLinear([ticks[0]!, ticks[ticks.length - 1]!], [height, 0]);

  const commands: string[] = [];
  let penDown = false;
  for (const { x, y } of points) {
    if (y === null) {
      penDown = false;
      continue;
    }
    commands.push(`${penDown ? "L" : "M"} ${toX(x)} ${toY(y)}`);
    penDown = true;
  }
  return { ticks, path: commands.join(" ") };
}
