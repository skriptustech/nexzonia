// The engineer's panel: the spec, the live Rust code, the traffic log and the shift's story.
// Redrawn whenever the game changes, which is a few times a second at most. Buttons carry a
// data-act that main.js handles.

import { BUILDINGS } from "./buildings.js";

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const button = (act, label, primary = false) => `<button class="${primary ? "primary" : ""}" data-act="${act}">${esc(label)}</button>`;
const caption = (text) => `<p class="caption">${esc(text)}</p>`;
const meter = (label, value, fill, kind) =>
  `<div class="meter"><div class="meter-label"><span>${esc(label)}</span><span>${esc(value)}</span></div>` +
  `<div class="meter-bar"><div class="${kind}" style="width:${(fill * 100).toFixed(1)}%"></div></div></div>`;

export function render(game, { levels, districts }) {
  return game.building ? buildMode(game) : shift(game, levels, districts);
}

function shift(game, levels, districts) {
  const level = levels[game.lvl];
  const n = level.cases.length;
  const verified = game.verified.filter(Boolean).length;
  const district = districts[level.district];
  const inDistrict = levels.flatMap((l, i) => (l.district === level.district ? [i] : []));
  const live = game.phase === "live" || game.phase === "paused";

  let html = `<header class="row spread">
    <div><h2>Shift ${inDistrict.indexOf(game.lvl) + 1}/${inDistrict.length} · ${esc(level.title)}</h2>
      <p class="muted small">${esc(district.name)} · ${district.pro ? "Pro district" : "free district"}</p></div>
    <div class="row">${live ? "" : button("build", `Build · ★${game.starsLeft()}`)}${button("account", game.signedIn ? "Account" : "Sign in")}</div>
  </header>
  <div class="row meters">
    ${meter("City trust", String(game.trust), game.trust / 100, game.trust > 50 ? "ok" : "bad")}
    ${meter("Verified", `${verified}/${n}`, verified / n, "accent")}
    ${live ? button("pause", game.phase === "paused" ? "Resume" : "Pause") : ""}
  </div>
  <section>${caption("WHAT THIS SERVICE MUST DO")}<p class="spec">${esc(level.spec)}</p></section>
  <section>${caption("LIVE CODE · RUST")}<div class="code">`;

  level.lines.forEach((line, i) => {
    if (!Array.isArray(line)) {
      html += `<div class="line">${esc(line)}</div>`;
      return;
    }
    const open = game.open === i;
    html += `<button class="line choice${open ? " open" : ""}" data-act="line:${i}" aria-expanded="${open}">
      <span>${esc(line[game.picks[i]])}</span><span class="change">${open ? "close" : "change"}</span></button>`;
    if (open) {
      line.forEach((option, j) => {
        html += `<button class="option${j === game.picks[i] ? " current" : ""}" data-act="pick:${i}:${j}">${esc(option.trim())}</button>`;
      });
    }
  });
  html += `</div><p class="muted small">Lines marked "change" can be swapped. Your pick deploys instantly.</p></section><section class="story">`;

  if (game.phase === "briefing" && game.locked()) {
    html += `<h1>${esc(district.name)} is a Pro district</h1>
      <p>${esc(district.name)} has bugs that took down real companies: leaking caches, overflowing counters, path traversal,
      race conditions and retry storms. Nexzonia Pro opens it, and every Pro district after it.</p>
      <div class="row">${button("account", game.signedIn ? "Get Pro" : "Sign in to get Pro", true)}${button("replay", "Replay Old Town")}</div>`;
  } else if (game.phase === "briefing") {
    html += `<h1>${esc(level.title)}</h1><p>${esc(level.story)}</p>`;
    if (game.stars.every((s) => s === 0)) {
      html += `<p>You're the on-call engineer for the city of Nex. Read what the service must do, then its Rust code.
        Go live and requests travel from Nex Square to the service. Failed requests cost the city's trust.
        Fix the code until every kind of request passes, and Nex grows.</p>`;
    }
    html += button("go", "Go live", true);
  } else if (live) {
    html += caption(game.phase === "paused" ? "LIVE TRAFFIC · PAUSED (space to resume)" : "LIVE TRAFFIC");
    for (const row of game.log) {
      const mark = row.outcome.ok ? " ✓" : ` ✗ expected ${row.outcome.want}`;
      html += `<p class="request ${row.outcome.ok ? "ok" : "bad"}">${esc(`${row.request} → ${row.outcome.got}`)}<b>${esc(mark)}</b></p>`;
    }
  } else if (game.phase === "won") {
    const stars = game.stars[game.lvl];
    const last = game.lvl + 1 === levels.length;
    const districtDone = last || levels[game.lvl + 1].district !== level.district;
    html += `<p class="stars">${"★".repeat(stars)}${"☆".repeat(3 - stars)}</p>
      <h1>Fixed: ${esc(level.lesson_title)}</h1><p>${esc(level.lesson)}</p>
      <p class="real"><b>It really happened. </b>${esc(level.real)}</p>
      <p class="grew">Nex grew: new homes went up around ${esc(level.title)}.</p>`;
    if (districtDone) {
      html += `<p>${esc(district.name)} is complete. Read the spec, watch what fails, change one thing, verify everything:
        that loop is the heart of software engineering.${last ? " The next district of Nex is under construction." : ""}</p>`;
    }
    const next = last ? "Play Old Town again" : districtDone ? `On to ${districts[levels[game.lvl + 1].district].name}` : "Next shift";
    html += button("next", next, true);
  } else {
    html += `<h1 class="outage">Outage!</h1>
      <p>Too many failed requests. The city lost trust in this service. Look at the ✗ requests: what did the code return, and what should it have returned?</p>
      ${button("retry", "Try this shift again", true)}`;
  }
  return html + "</section>";
}

/** Spend stars on the city: pick a building (or Remove), then tap a green tile. */
function buildMode(game) {
  const left = game.starsLeft();
  const tools = [
    ...BUILDINGS.map((b, i) => ({ tool: i, name: b.people > 0 ? `${b.name}  ·  +${b.people} people` : b.name, cost: `★${b.cost}`, affordable: b.cost <= left })),
    { tool: "remove", name: "Remove a building", cost: "refund", affordable: true },
  ];
  return `<header class="row spread">
      <div><h1>Build Nex</h1><p class="gold">★${left} to spend · earn more by fixing shifts</p></div>
      ${button("build", "Back to the shift", true)}
    </header>
    <p>Pick a building, then tap a green tile in the city. You can build on free land in your districts. Removing a building gives its stars back.</p>
    <div class="tools">${tools
      .map(
        (t) => `<button class="tool${game.tool === t.tool ? " chosen" : ""}${t.affordable ? "" : " dim"}" data-act="tool:${t.tool}" aria-pressed="${game.tool === t.tool}">
          <span>${esc(t.name)}</span><span class="cost">${esc(t.cost)}</span></button>`,
      )
      .join("")}</div>
    ${game.city.length > 0 ? `<p class="muted small">You've built ${game.city.length} so far.</p>` : ""}`;
}
