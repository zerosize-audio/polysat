// The moving pictures of the guide. The curves are those of src/curve.rs, src/leveller.rs and
// src/tanh.rs, and the ranges those of plugin/src/spec.rs.
"use strict";

const clamp = (v, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
const ratio = db => 10 ** (db / 20);
const decibel = (lo, hi) => ({
  v: n => lo + (hi - lo) * n,
  at: v => (v - lo) / (hi - lo),
  t(n) {
    const v = Math.round(this.v(n) * 10) / 10;
    return `${v > 0 ? "+" : ""}${(v || 0).toFixed(1)} dB`;
  },
});
const percent = (lo, hi, sign) => ({
  v: n => (lo + (hi - lo) * n) / 100,
  at: v => (100 * v - lo) / (hi - lo),
  t(n) { const v = Math.round(this.v(n) * 100); return `${sign && v > 0 ? "+" : ""}${v || 0} %`; },
});
const pick = (values, unit = "") => ({
  v: n => values[Math.round(n * (values.length - 1))],
  at: v => values.indexOf(v) / (values.length - 1),
  t(n) { return this.v(n) + unit; },
  step: 1 / (values.length - 1),
});

// Each of the two pictures is W wide and H high.
const W = 400, H = 300, TOP = 34, BASE = 268, LEFT = 20, RIGHT = 380;
const path = pts => "M" + pts.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join("L");
const text = (x, y, s, anchor = "start") => `<text x="${x}" y="${y}" text-anchor="${anchor}">${s}</text>`;
const line = (x1, y1, x2, y2, c = "g") => `<path class="${c}" d="M${x1} ${y1}L${x2} ${y2}"/>`;

/** The flat-top polynomial of order `n`: S(u) = T(u + bias) - T(bias). */
function flatTop(n, odd, bias) {
  const c = [];
  for (let k = 0, b = 1; k <= n; b *= (n - k) / (k + 1), k++) c.push((k % 2 ? -b : b) / (2 * k + 1));
  const whole = v => {
    const s = v * v;
    return v * (1 - odd + odd * c.reduceRight((sum, k) => sum * s + k, 0));
  };
  return u => whole(clamp(u + bias, -1, 1)) - whole(bias);
}

/** Where the leveller holds a sine with `peak`, both as parts of the curve's range. */
const MARGIN = 3;
const held = peak => peak * (1 + (1 + 10 ** (0.4 * MARGIN)) * peak ** 8) ** (-1 / 8);

/** The level of each of the first `count` bins of one period of `wave`. */
function bins(wave, count) {
  const n = wave.length, out = [];
  for (let k = 1; k <= count; k++) {
    let re = 0, im = 0;
    for (let i = 0; i < n; i++) {
      const a = (2 * Math.PI * ((i * k) % n)) / n;
      re += wave[i] * Math.cos(a);
      im += wave[i] * Math.sin(a);
    }
    out.push(Math.hypot(re, im));
  }
  return out;
}
const sampled = (n, f) => Array.from({ length: n }, (_, i) => f((2 * Math.PI * i) / n));

/** A curve from `-range` to `range`, lit as far as `used`, in the box from x0 to x1. */
function graph(curve, range, used, x0 = LEFT, x1 = RIGHT) {
  const mid = (x0 + x1) / 2, half = (x1 - x0) / 2, cy = (TOP + BASE) / 2, tall = (BASE - TOP) / 2;
  const top = Math.max(Math.abs(curve(range)), Math.abs(curve(-range)), 1e-9);
  const place = u => [mid + u * half, cy - (curve(u) / top) * tall];
  const between = (lo, hi) => path(Array.from({ length: 97 }, (_, i) => place(lo + ((hi - lo) * i) / 96)));
  const slope = (curve(1e-4) - curve(-1e-4)) / 2e-4, end = Math.min(top / Math.max(slope, 1e-6), 1);
  const u = Math.min(used, range), [ax, ay] = place(-u), [bx, by] = place(u);
  const lit = used <= 0 ? "" : `<rect class="area" x="${ax.toFixed(1)}" y="${TOP}" width="${(bx - ax).toFixed(1)}" height="${BASE - TOP}"/>`
    + `<path class="wave" d="${between(-u, u)}"/>`
    + [[ax, ay], [bx, by]].map(([x, y]) => `<circle class="end" cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="4"/>`).join("");
  return line(x0, cy, x1, cy) + line(mid, TOP, mid, BASE)
    + `<path class="dash" d="${path([-end, end].map(v => [mid + v * half, cy - ((v * slope) / top) * tall]))}"/>`
    + `<path class="thin" d="${between(-range, range)}"/>` + lit;
}

const FLOOR = -96;
const height = db => (clamp(1 - db / FLOOR)) * (BASE - TOP);
const scale = () => [-24, -48, -72].map(db => line(LEFT, BASE - height(db), RIGHT, BASE - height(db))
  + text(RIGHT, BASE - height(db) - 5, `${db}`, "end")).join("") + line(LEFT, BASE, RIGHT, BASE);
const bar = (x, w, db, c) => {
  const h = height(db);
  return h < 0.5 ? "" : `<rect class="${c}" x="${(x - w / 2).toFixed(1)}" y="${(BASE - h).toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" rx="1"/>`;
};

const SOUND = ["SOUND", decibel(-60, 0), -12], DRIVE = decibel(-24, 60), BAND = decibel(-24, 24);

const TOYS = {
  polynomial: {
    knobs: [SOUND, ["DRIVE", DRIVE, 12], ["ODD", percent(0, 100), 1], ["EVEN", percent(-50, 50, true), 0.2], ["ORDER", pick([3, 7, 15]), 7]],
    names: ["The curve, and what the sound uses", "The harmonics of a sine"],
    draw([sound, drive, odd, even, n]) {
      const curve = flatTop(n, odd, even), range = 1 - Math.abs(even);
      const used = held(ratio(sound + drive) / range) * range;
      const count = 2 * n + 1, levels = bins(sampled(512, a => curve(used * Math.sin(a))), count);
      const step = (RIGHT - LEFT - 26) / count;
      const bars = levels.map((v, i) => {
        const x = LEFT + step * (i + 0.5), k = i + 1;
        const name = count < 16 ? k % 2 : k % 4 === 1 || k === count;
        return bar(x, clamp(step * 0.5, 3, 20), 20 * Math.log10(v / levels[0] + 1e-9), i ? "made" : "own")
          + (name ? text(x, H - 14, k, "middle") : "");
      });
      return [graph(curve, range, used), scale() + bars.join("")];
    },
  },
  tanh: {
    knobs: [SOUND, ["DRIVE", DRIVE, 30], ["RATE", pick([2, 4, 8, 16], "x"), 4]],
    names: ["The curve, and what the sound uses", "A tone of 5.25 kHz, and what folds back"],
    draw([sound, drive, rate]) {
      const d = ratio(drive), used = ratio(sound);
      // 7 periods in 64 samples at 48 kHz. Run at `rate` times that, this holds exactly what folds back.
      const wave = Array.from({ length: 64 * rate }, (_, i) => Math.tanh(d * used * Math.sin((2 * Math.PI * ((7 * i) % (64 * rate))) / (64 * rate))));
      const levels = bins(wave, 26), x = k => LEFT + ((RIGHT - LEFT - 26) * k * 0.75) / 20;
      const bars = levels.map((v, i) => bar(x(i + 1), 7, 20 * Math.log10(v / levels[6] + 1e-9), i === 6 ? "own" : i === 20 ? "made" : "bad"));
      const marks = [5, 10, 15, 20].map(k => text(x(k / 0.75), H - 14, k === 20 ? "20 kHz" : k, "middle"));
      return [graph(u => Math.tanh(d * u) / d, 1, used), scale() + bars.join("") + marks.join("")];
    },
  },
  "tanh-3-band": {
    knobs: [SOUND, ["DRIVE", DRIVE, 18], ["LOW", BAND, 0], ["MID", BAND, 0], ["HIGH", BAND, 0]],
    names: ["A curve for each band", "A loud bass with a quiet tone above it"],
    draw([sound, drive, ...own]) {
      const d = own.map(v => ratio(drive + v)), all = ratio(drive);
      // The parts of the sound in the three bands: a bass, and a tone in the middle band.
      const loud = ratio(sound), parts = [0.85 * loud, 0.15 * loud, 0];
      const wide = (RIGHT - LEFT) / 3;
      const graphs = ["LOW", "MID", "HIGH"].map((name, i) => {
        const x = LEFT + wide * i + 6, curve = u => Math.tanh(d[i] * u) / d[i];
        return graph(curve, 1, parts[i], x, x + wide - 12) + text(x + (wide - 12) / 2, H - 14, name, "middle");
      });
      const wave = f => {
        const pts = Array.from({ length: 721 }, (_, i) => f(parts[0] * Math.sin((4 * Math.PI * i) / 720), parts[1] * Math.sin((64 * Math.PI * i) / 720)));
        const top = Math.max(...pts.map(Math.abs), 1e-9);
        return mid => `<path class="wave" d="${path(pts.map((v, i) => [LEFT + ((RIGHT - LEFT) * i) / 720, mid - (v / top) * 42]))}"/>`;
      };
      const one = wave((a, b) => Math.tanh(all * (a + b))), three = wave((a, b) => Math.tanh(d[0] * a) / d[0] + Math.tanh(d[1] * b) / d[1]);
      return [graphs.join(""), text(LEFT, 46, "TANH") + one(104) + text(LEFT, 176, "TANH 3-BAND") + three(234)];
    },
  },
};

function toy(root, { knobs, names, draw }) {
  const at = knobs.map(([, map, start]) => map.at(start));
  root.innerHTML = `<div class="views">${names.map(name => `<div class="view"><svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${name}">${text(LEFT, 20, name)}<g></g></svg></div>`).join("")}</div>
    <div class="read">${knobs.map(([name, map], k) => `<label><span>${name}</span><output></output><input type="range" min="0" max="1" step="${map.step ?? 0.001}" value="${at[k]}" aria-label="${name}"></label>`).join("")}</div>`;
  const pictures = root.querySelectorAll("g"), outputs = root.querySelectorAll("output"), inputs = root.querySelectorAll("input");
  const show = () => {
    knobs.forEach(([, map], k) => {
      outputs[k].textContent = map.t(at[k]);
      inputs[k].setAttribute("aria-valuetext", map.t(at[k]));
    });
    draw(knobs.map(([, map], k) => map.v(at[k]))).forEach((svg, i) => { pictures[i].innerHTML = svg; });
  };
  inputs.forEach((input, k) => input.addEventListener("input", () => { at[k] = +input.value; show(); }));
  show();
}
for (const root of document.querySelectorAll(".toy")) toy(root, TOYS[root.dataset.type]);

// The demo: a click on a part plays from there, and the part that plays is lit. Each is two bars at 106 BPM.
{
  const audio = document.querySelector("audio"), parts = [...document.querySelectorAll(".parts button")];
  const long = (8 * 60) / 106;
  // The parts are the player. The browser's own is there for who has no scripts.
  audio.controls = false;
  const bar = document.createElement("div");
  bar.className = "play";
  bar.innerHTML = "<button></button><span></span>";
  audio.after(bar);
  const [button, time] = bar.children;
  button.addEventListener("click", () => (audio.paused ? audio.play() : audio.pause()));
  const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  const show = () => {
    button.textContent = audio.paused ? "play" : "pause";
    time.textContent = `${clock(audio.currentTime)} of 0:36`;
    parts.forEach((b, i) => {
      const done = clamp(audio.currentTime / long - i);
      b.style.setProperty("--done", done);
      b.classList.toggle("now", !audio.paused && done > 0 && (done < 1 || i === parts.length - 1));
    });
  };
  const follow = () => { show(); if (!audio.paused) requestAnimationFrame(follow); };
  parts.forEach((b, i) => b.addEventListener("click", () => {
    const go = () => { audio.currentTime = i * long + 0.01; };
    if (audio.readyState) go(); else audio.addEventListener("loadedmetadata", go, { once: true });
    audio.play();
  }));
  audio.addEventListener("play", follow);
  for (const e of ["pause", "seeked"]) audio.addEventListener(e, show);
  show();
}

// A number on the drawing and its line in the legend light up together.
for (const a of document.querySelectorAll(".front a")) {
  const own = document.querySelector(a.getAttribute("href"));
  for (const el of [a, own]) {
    el.addEventListener("pointerenter", () => [a, own].forEach(x => x.classList.add("hot")));
    el.addEventListener("pointerleave", () => [a, own].forEach(x => x.classList.remove("hot")));
  }
}

// The index follows the page.
const links = new Map([...document.querySelectorAll(".index a")].map(a => [a.getAttribute("href").slice(1), a]));
const parts = [...links.keys()].map(id => document.getElementById(id));
let here = null;
const follow = () => {
  const end = innerHeight + scrollY >= document.documentElement.scrollHeight - 4;
  const now = end ? parts.at(-1) : parts.findLast(p => p.getBoundingClientRect().top < 160);
  const a = now ? links.get(now.id) : null;
  if (a === here) return;
  here?.classList.remove("here");
  here = a;
  if (!a) return;
  a.classList.add("here");
  const list = a.parentElement;
  if (list.scrollWidth > list.clientWidth) list.scrollLeft = a.offsetLeft - 20;
};
addEventListener("scroll", follow, { passive: true });
follow();
