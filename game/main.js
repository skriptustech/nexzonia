// Nex, a city in the world of Nexzonia, runs on Rust. Its services break with bugs that broke
// real systems; fix them and the city grows.
//
// levels.json is written by `cargo test -p nex-levels` (levels/): every answer the game shows is
// what the real Rust code returns.

import { createCity } from "./city.js";
import { render } from "./panel.js";
import { format, parse, spent } from "./buildings.js";

/** Every district's stars, despite the name (kept so earlier saves still load). */
const STARS_KEY = "nex.old-town.stars";
const CITY_KEY = "nex.city";

const store = {
  get(k) {
    try {
      return localStorage.getItem(k);
    } catch {
      return null;
    }
  },
  set(k, v) {
    try {
      localStorage.setItem(k, v);
    } catch {}
  },
};

/**
 * Progress lives in the browser, and in the player's account when signed in. The server merges
 * saves (best stars win), so sending ours and keeping its answer syncs both ways. Offline, or with
 * no server, the game plays on with what the browser already has.
 */
async function syncAccount() {
  try {
    const me = await fetch("/api/me").then((r) => r.json());
    store.set("nex.signed-in", me.signedIn ? "1" : "0");
    store.set("nex.pro", me.pro ? "1" : "0");
    if (me.signedIn) {
      // A city built on this device is sent; otherwise the account's city comes down.
      const body = JSON.stringify({ stars: store.get(STARS_KEY) ?? "", city: store.get(CITY_KEY) || undefined });
      const synced = await fetch("/api/progress", { method: "PUT", body }).then((r) => r.json());
      store.set(STARS_KEY, synced.stars);
      store.set(CITY_KEY, synced.city ?? "");
    }
  } catch {}
}

const sounds = Object.fromEntries(["deploy", "fail", "fixed"].map((s) => [s, new Audio(`assets/sounds/${s}.mp3`)]));
function sound(name) {
  sounds[name].cloneNode().play().catch(() => {});
}

const [data] = await Promise.all([fetch("levels.json").then((r) => r.json()), syncAccount()]);
const { levels, districts } = data;

const saved = (store.get(STARS_KEY) ?? "").split(",");
const game = {
  lvl: 0,
  /** The option live on each line of code (0 on fixed lines). */
  picks: [],
  /** The line whose options are showing, or null. */
  open: null,
  trust: 100,
  /** Which requests have passed since the last deploy or failure. */
  verified: [],
  deck: [],
  /** briefing, live, paused, won or lost. */
  phase: "briefing",
  /** Newest first. */
  log: [],
  /** Stars earned per level; 0 means not fixed yet. */
  stars: levels.map((_, i) => (/^[0-3]$/.test(saved[i]) ? Number(saved[i]) : 0)),
  signedIn: store.get("nex.signed-in") === "1",
  pro: store.get("nex.pro") === "1",
  /** What the player built with stars. */
  city: parse(store.get(CITY_KEY) ?? "") ?? [],
  building: false,
  /** The build tool: an index into BUILDINGS, or "remove" (refunding its stars). */
  tool: 1,
  rng: 0x9e3779b9,

  /** The shift is in a Pro district and this player has no Pro pass. */
  locked() {
    return districts[levels[this.lvl].district].pro && !this.pro;
  },
  /** Stars earned on shifts and not yet spent on buildings. */
  starsLeft() {
    return Math.max(this.stars.reduce((a, b) => a + b, 0) - spent(this.city), 0);
  },
  save() {
    const [stars, city] = [this.stars.join(","), format(this.city)];
    store.set(STARS_KEY, stars);
    store.set(CITY_KEY, city);
    // Fire and forget: the server keeps the best stars, so a lost save is caught up by the next.
    if (this.signedIn) fetch("/api/progress", { method: "PUT", body: JSON.stringify({ stars, city }) }).catch(() => {});
  },
  start(lvl) {
    const level = levels[lvl];
    Object.assign(this, { lvl, picks: level.lines.map(() => 0), open: null, trust: 100, verified: level.cases.map(() => false), deck: [], phase: "briefing", log: [] });
  },
  /** The next request: every case once per round, in a shuffled order. */
  nextCase() {
    if (this.deck.length === 0) {
      this.deck = levels[this.lvl].cases.map((_, i) => i);
      for (let i = this.deck.length - 1; i > 0; i--) {
        this.rng = (this.rng ^ (this.rng << 13)) >>> 0;
        this.rng = (this.rng ^ (this.rng >>> 17)) >>> 0;
        this.rng = (this.rng ^ (this.rng << 5)) >>> 0;
        const j = this.rng % (i + 1);
        [this.deck[i], this.deck[j]] = [this.deck[j], this.deck[i]];
      }
    }
    return this.deck.pop();
  },
  /** What the live code answers to request `c`: combination k picks option (k / stride) % n on each choice line. */
  serve(c) {
    const level = levels[this.lvl];
    let [combo, stride] = [0, 1];
    level.lines.forEach((line, i) => {
      if (Array.isArray(line)) {
        combo += this.picks[i] * stride;
        stride *= line.length;
      }
    });
    const [got, want] = [level.answers[combo][c], level.cases[c].want];
    return { got, want, ok: got === want };
  },
};
game.start(Math.max(game.stars.findIndex((s) => s === 0), 0));

const panel = document.getElementById("panel");
const city = await createCity(document.getElementById("city"), {
  levels,
  districts,
  game,
  sound,
  onArrived: receive,
  onBuilt() {
    game.save();
    changed();
  },
});
document.getElementById("loading").remove();

function changed() {
  panel.innerHTML = render(game, data);
  city.sync();
}

panel.addEventListener("click", (ev) => {
  const [act, a, b] = (ev.target.closest("[data-act]")?.dataset.act ?? "").split(":");
  switch (act) {
    case "line":
      game.open = game.open === Number(a) ? null : Number(a);
      break;
    case "pick":
      game.open = null;
      if (game.picks[a] !== Number(b)) {
        game.picks[a] = Number(b);
        game.verified.fill(false);
        sound("deploy");
      }
      break;
    case "go":
      if (game.locked()) return;
      game.phase = "live";
      nextRequest = 0.8;
      break;
    case "pause":
      togglePause();
      break;
    case "next":
      game.start((game.lvl + 1) % levels.length);
      break;
    case "retry":
      game.start(game.lvl);
      break;
    case "replay":
      game.start(0);
      break;
    case "account":
      location.href = "/account";
      return;
    case "build":
      if (game.phase === "live" || game.phase === "paused") return;
      game.building = !game.building;
      break;
    case "tool":
      game.tool = a === "remove" ? a : Number(a);
      break;
    default:
      return;
  }
  changed();
});

function togglePause() {
  game.phase = { live: "paused", paused: "live" }[game.phase] ?? game.phase;
}

addEventListener("keydown", (ev) => {
  // A focused button takes space for itself.
  if (ev.code !== "Space" || ev.target.closest?.("button, a, input")) return;
  ev.preventDefault();
  togglePause();
  changed();
});

/** Scores a request when it reaches the service. */
function receive(row, c) {
  if (game.phase !== "live" && game.phase !== "paused") return;
  if (row.outcome.ok) {
    game.verified[c] = true;
  } else {
    game.verified.fill(false);
    game.trust = Math.max(game.trust - 15, 0);
  }
  game.log.unshift(row);
  game.log.length = Math.min(game.log.length, 8);
  if (game.verified.every(Boolean)) {
    const stars = game.trust >= 80 ? 3 : game.trust >= 50 ? 2 : 1;
    game.stars[game.lvl] = Math.max(game.stars[game.lvl], stars);
    game.phase = "won";
    game.save();
  } else if (game.trust === 0) {
    game.phase = "lost";
  }
  changed();
}

/** Seconds until the next request; one is sent every `interval` seconds while the shift is live. */
let nextRequest = 0;
function traffic(dt) {
  if (game.phase !== "live") return;
  nextRequest -= dt;
  if (nextRequest > 0) return;
  const level = levels[game.lvl];
  nextRequest = level.interval;
  const c = game.nextCase();
  city.dispatch({ request: `${level.call}(${level.cases[c].args})`, outcome: game.serve(c) }, c);
}

changed();
let last = performance.now();
requestAnimationFrame(function frame(now) {
  // A hidden tab pauses frames; don't let the city leap ahead when it comes back.
  const dt = Math.min((now - last) / 1000, 0.25);
  last = now;
  traffic(dt);
  city.frame(dt, now / 1000);
  requestAnimationFrame(frame);
});
