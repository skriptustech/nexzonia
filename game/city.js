// The city of Nex: an isometric diorama of Kenney tiles. Requests travel from Nex Square to the
// service on shift, and every fixed service builds new homes around it.

import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { BUILDINGS, people } from "./buildings.js";

/** Below this width the panel sits under the city and only the shift's label shows. */
export const NARROW = 760;
const HALF = 6;
const HOMES_PER_FIX = 7;
/** Kenney's straight road runs along Z; this turns it to run along X. */
const ROAD_ALONG_X = Math.PI / 2;
const Y = new THREE.Vector3(0, 1, 0);

/**
 * A Kenney model: its file under assets/models/, the scale that fits it to the city's tiles, the
 * centre of its footprint (some kits don't centre their models), its height once scaled, and how
 * far it reaches below its origin before scaling (so it can stand on the ground).
 */
const m = (path, scale, cx, cz, height, sink = 0) => ({ path, scale, cx, cz, height: height * scale, sink });

/** What each building in the catalogue (BUILDINGS in buildings.js) looks like, in its order. */
const CATALOGUE = [
  m("suburban/tree-large", 1.8, 0, 0, 0.77),
  m("suburban/building-type-c", 0.7, 0, 0, 1.03),
  m("commercial/building-c", 0.9, 0, 0, 0.89),
  m("industrial/windmill", 0.8, 0, 0, 1.81, 0.36),
  m("industrial/water-tower", 0.8, 0, 0, 2.14),
  m("commercial/building-skyscraper-a", 0.75, 0, 0, 2.88),
];

/**
 * Each district's square (its centre tile) and the square's name, in districts order. Districts
 * are islands of (2 * HALF + 1) tiles, joined by bridges along the main road.
 */
const SQUARES = [
  { x: 0, z: 0, name: "Nex Square" },
  { x: 15, z: 0, name: "Harbor Square" },
];

/** Each service's tile, the road tile in front of it and its building, in levels order. */
const SERVICES = [
  // Old Town: Nex Bank, Spaceport, Passport Office, City Records, Clock Tower.
  [[-2, -1], [-2, 0], m("commercial/building-skyscraper-e", 0.8, 0, 0, 4.08)],
  [[3, 1], [3, 0], m("industrial/building-j", 0.85, -0.435, 0.27, 0.86)],
  [[1, 3], [0, 3], m("commercial/building-n", 0.55, 0, 0, 2.48)],
  [[-1, -4], [0, -4], m("commercial/building-k", 0.6, 0, 0, 1.47)],
  [[-4, 1], [-4, 0], m("commercial/building-skyscraper-b", 0.8, 0, 0, 4.48)],
  // Harbor: Ferry Terminal, Harbor Radio, Customs House, Fish Market, Shipyard.
  [[16, -5], [15, -5], m("commercial/building-e", 0.7, 0, 0, 0.89)],
  [[12, -1], [12, 0], m("commercial/building-skyscraper-d", 0.75, 0, 0, 5.47)],
  [[14, -3], [15, -3], m("industrial/building-o", 0.85, -0.44, 0.62, 0.92)],
  [[16, 4], [15, 4], m("industrial/building-h", 0.8, -0.58, 0.275, 0.73)],
  [[19, -1], [19, 0], m("industrial/building-m", 0.7, 0, 0, 1.52)],
].map(([at, road, look]) => ({ x: at[0], z: at[1], road: { x: road[0], z: road[1] }, look }));

/** Homes each district builds as its services are fixed: suburban houses in Old Town, town blocks in Harbor. */
const HOMES = [
  [
    m("suburban/building-type-a", 0.7, 0, 0, 0.83),
    m("suburban/building-type-c", 0.7, 0, 0, 1.03),
    m("suburban/building-type-e", 0.7, 0, 0, 1.14),
    m("suburban/building-type-f", 0.65, 0, 0, 1.14),
    m("suburban/building-type-k", 0.8, 0, 0, 1.15),
  ],
  [
    m("commercial/building-a", 0.9, 0, 0, 1.29),
    m("commercial/building-c", 0.9, 0, 0, 0.89),
    m("commercial/building-f", 0.9, 0, 0, 1.69),
    m("commercial/building-g", 0.9, 0, 0, 1.69),
  ],
];
const CONTAINERS = [m("industrial/shipping-container-a", 0.8, 0, 0, 0.35), m("industrial/shipping-container-b", 0.8, 0, 0, 0.35)];

/** Boats on the sea: model, where, heading, and the radius they circle at (0 stays moored). */
const BOATS = [
  [m("watercraft/ship-ocean-liner-small", 0.22, 0, 3.04, 8.93), [16, -0.66, -8.4], Math.PI / 2, 0],
  [m("watercraft/boat-fishing-small", 0.3, 0, 0, 2.6), [16.6, -0.66, 8], 0.4, 0],
  [m("watercraft/boat-sail-a", 0.3, 0, 0.1, 3.87), [19, -0.66, 9.6], 0, 2.2],
  [m("watercraft/boat-tug-a", 0.3, 0, 0, 2.24), [23.4, -0.66, -2], 0, 1.4],
  [m("watercraft/boat-sail-a", 0.3, 0, 0.1, 3.87), [-3, -0.66, 9], 0, 2.6],
];

/** Cars commuting back and forth along the roads (never through a square's fountain). */
const CARS = [
  [m("cars/taxi", 0.22, 0, 0, 1.65), [1, 0, 0], [14, 0, 0], 0],
  [m("cars/sedan", 0.22, 0, 0, 1.45), [14, 0, 0], [1, 0, 0], 0.5],
  [m("cars/sedan", 0.22, 0, 0, 1.45), [0, 0, 1], [0, 0, 6], 0.2],
  [m("cars/taxi", 0.22, 0, 0, 1.65), [-6, 0, 0], [-1, 0, 0], 0.7],
  [m("cars/sedan", 0.22, 0, 0, 1.45), [15, 0, -6], [15, 0, -1], 0.4],
];

const TILE_MODELS = ["pavement-fountain", "road-straight", "road-straight-lightposts", "grass", "grass-trees", "grass-trees-tall"];

const srgb = (r, g, b) => new THREE.Color().setRGB(r, g, b, THREE.SRGBColorSpace);
const tile = (x, z) => new THREE.Vector3(x, 0, z);
const key = (x, z) => `${x},${z}`;

/** The district whose island holds tile (x, z), or -1 for the sea and bridges. */
function districtOf(x, z) {
  return SQUARES.findIndex((c) => Math.max(Math.abs(x - c.x), Math.abs(z - c.z)) <= HALF);
}

/** Roads cross each island through its square; bridges carry the east-west road between islands. */
function isRoad(x, z) {
  const d = districtOf(x, z);
  if (d >= 0) return x === SQUARES[d].x || z === SQUARES[d].z;
  return z === 0 && x > SQUARES[0].x && x < SQUARES[SQUARES.length - 1].x;
}

/** Sets an object so the model's footprint is centred on `at`, turned by `turn` about Y. */
function place(obj, look, at, turn = 0) {
  const q = new THREE.Quaternion().setFromAxisAngle(Y, turn);
  const offset = new THREE.Vector3(look.cx, -look.sink, look.cz).multiplyScalar(look.scale).applyQuaternion(q);
  obj.position.copy(at).sub(offset);
  obj.quaternion.copy(q);
  obj.scale.setScalar(look.scale);
  return obj;
}

/**
 * Builds the city in `container` and returns its controls. `game` is read every frame; the city
 * changes it only when the player builds, then calls `onBuilt`. `onArrived(row, case)` fires
 * when a request reaches its service.
 */
export async function createCity(container, { levels, districts, game, sound, onArrived, onBuilt }) {
  if (SERVICES.length !== levels.length) throw new Error("every level needs a service on the map");
  if (SQUARES.length !== districts.length) throw new Error("every district needs an island");

  const loader = new GLTFLoader();
  const paths = new Set([
    ...TILE_MODELS,
    ...[CATALOGUE, SERVICES.map((s) => s.look), HOMES.flat(), CONTAINERS, BOATS.map((b) => b[0]), CARS.map((c) => c[0])].flat().map((l) => l.path),
  ]);
  const models = new Map(
    await Promise.all(
      [...paths].map(async (p) => {
        const { scene } = await loader.loadAsync(`assets/models/${p}.glb`);
        scene.traverse((o) => {
          if (o.isMesh) o.castShadow = o.receiveShadow = true;
        });
        return [p, scene];
      }),
    ),
  );

  const scene = new THREE.Scene();
  scene.background = srgb(0.75, 0.89, 0.95);
  /** A copy of a loaded model, added to the scene. */
  const spawn = (path) => {
    const obj = models.get(path).clone();
    scene.add(obj);
    return obj;
  };
  const remove = (obj) => scene.remove(obj);

  const renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  container.prepend(renderer.domElement);

  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 200);
  scene.add(new THREE.AmbientLight(srgb(1, 0.97, 0.92), 1.6));
  const sun = new THREE.DirectionalLight(0xffffff, 2.8);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  Object.assign(sun.shadow.camera, { left: -16, right: 16, top: 16, bottom: -16, near: 1, far: 60 });
  sun.shadow.bias = -0.0005;
  scene.add(sun, sun.target);

  // The islands: earth and a sandy rim under each district's tiles, in one sea. The earth's top
  // sits just below y = 0, where the road's asphalt lies, so the two never fight for the same pixels.
  const slab = (w, h, at, color) => {
    const mesh = new THREE.Mesh(new THREE.BoxGeometry(w, h, w), new THREE.MeshStandardMaterial({ color, roughness: 0.9 }));
    mesh.position.copy(at);
    mesh.receiveShadow = true;
    scene.add(mesh);
  };
  const side = 2 * HALF + 1;
  for (const c of SQUARES) {
    slab(side, 0.6, new THREE.Vector3(c.x, -0.31, c.z), srgb(0.55, 0.4, 0.27));
    slab(side + 0.8, 0.3, new THREE.Vector3(c.x, -0.45, c.z), srgb(0.92, 0.85, 0.64));
  }
  slab(400, 0.1, new THREE.Vector3(0, -0.62, 0), srgb(0.29, 0.62, 0.78));

  // Every tile of every island, plus the bridges between them.
  const tiles = [];
  for (const c of SQUARES) for (let x = -HALF; x <= HALF; x++) for (let z = -HALF; z <= HALF; z++) tiles.push({ x: c.x + x, z: c.z + z });
  const bridges = [];
  for (let x = SQUARES[0].x; x < SQUARES[SQUARES.length - 1].x; x++) if (districtOf(x, 0) < 0) bridges.push({ x, z: 0 });

  // Plots for homes: tiles beside a road. Each fix builds the plots of its district nearest its service.
  const isService = (p) => SERVICES.some((s) => s.x === p.x && s.z === p.z);
  const besideRoad = (p) => [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dz]) => districtOf(p.x + dx, p.z + dz) >= 0 && isRoad(p.x + dx, p.z + dz));
  const allPlots = tiles.filter((p) => !isRoad(p.x, p.z) && besideRoad(p) && !isService(p));
  const free = [...allPlots];
  /** Plots and the level whose fix builds a home there. */
  const plots = [];
  SERVICES.forEach((s, lvl) => {
    const district = districtOf(s.x, s.z);
    const inDistrict = (p) => (districtOf(p.x, p.z) === district ? 1 : 0);
    const d2 = (p) => (p.x - s.x) ** 2 + (p.z - s.z) ** 2;
    // Nearest plots of the district last, so they pop off first.
    free.sort((a, b) => inDistrict(a) - inDistrict(b) || d2(b) - d2(a));
    for (let i = 0; i < HOMES_PER_FIX && free.length && inDistrict(free[free.length - 1]); i++) {
      plots.push({ ...free.pop(), lvl, built: false });
    }
  });

  // Free land: tiles the player may build on, and what stands there now (trees, a container).
  const land = new Map();
  let seed = 7;
  const rand = () => {
    seed = (Math.imul(seed, 1_664_525) + 1_013_904_223) >>> 0;
    return (seed >>> 8) / (1 << 24);
  };
  for (const p of [...tiles, ...bridges]) {
    const at = tile(p.x, p.z);
    if (SQUARES.some((c) => c.x === p.x && c.z === p.z)) {
      spawn("pavement-fountain").position.copy(at);
    } else if (isRoad(p.x, p.z)) {
      const road = spawn(Math.abs(p.x + p.z) % 3 === 0 ? "road-straight-lightposts" : "road-straight");
      road.position.copy(at);
      road.rotation.y = p.z === 0 ? ROAD_ALONG_X : 0;
    } else if (isService(p) || allPlots.some((q) => q.x === p.x && q.z === p.z)) {
      spawn("grass").position.copy(at);
    } else {
      const roll = rand();
      const turn = Math.floor(rand() * 4) * (Math.PI / 2);
      // Harbor's spare land is a container yard; Old Town's is parkland.
      if (districtOf(p.x, p.z) === 1 && roll < 0.14) {
        const ground = spawn("grass");
        ground.position.copy(at);
        const c = CONTAINERS[Math.floor(roll * 100) % CONTAINERS.length];
        land.set(key(p.x, p.z), [ground, place(spawn(c.path), c, tile(p.x, p.z).setY(0.05), turn)]);
        continue;
      }
      const name = roll < 0.12 ? "grass-trees-tall" : roll < 0.32 ? "grass-trees" : "grass";
      const ground = spawn(name);
      ground.position.copy(at);
      ground.rotation.y = turn;
      land.set(key(p.x, p.z), name === "grass" ? [] : [ground]);
    }
  }

  // Each service's building, a beacon that lights once it's fixed, and its name.
  const top = (i) => tile(SERVICES[i].x, SERVICES[i].z).add(new THREE.Vector3(0, SERVICES[i].look.height, 0));
  const sphere = new THREE.IcosahedronGeometry(1, 2);
  /** Unlit and untouched by tone mapping, so it reads as light. Transparent ones fade by opacity. */
  const glow = (color, transparent = false) => new THREE.MeshBasicMaterial({ color, toneMapped: false, transparent });
  const beacons = SERVICES.map((s, i) => {
    place(spawn(s.look.path), s.look, tile(s.x, s.z), Math.atan2(s.road.x - s.x, s.road.z - s.z));
    const beacon = new THREE.Mesh(sphere, glow(srgb(0.3, 0.95, 0.55)));
    beacon.position.copy(top(i)).add(new THREE.Vector3(0, 0.25, 0));
    beacon.scale.setScalar(0.14);
    scene.add(beacon);
    return beacon;
  });

  const tags = [
    ...levels.map((l, i) => ({ at: top(i).add(new THREE.Vector3(0, 0.5, 0)), service: i, text: l.title })),
    ...SQUARES.map((c) => ({ at: tile(c.x, c.z).add(new THREE.Vector3(0, 0.8, 0)), service: null, text: c.name })),
  ].map((t) => {
    const el = document.createElement("div");
    el.className = "tag";
    el.textContent = t.text;
    container.append(el);
    return { ...t, el, shown: "" };
  });

  const boats = BOATS.map(([look, at, heading, radius]) => {
    const obj = place(spawn(look.path), look, new THREE.Vector3(...at), heading);
    obj.rotation.order = "YXZ";
    return { obj, at: new THREE.Vector3(...at), heading, radius };
  });
  const cars = CARS.map(([look, from, to, k]) => ({
    obj: place(spawn(look.path), look, new THREE.Vector3(...from)),
    from: new THREE.Vector3(...from),
    to: new THREE.Vector3(...to),
    k,
  }));

  // The broken service: a bobbing marker and a plume of smoke.
  const marker = new THREE.Mesh(new THREE.ConeGeometry(0.22, 0.45, 20), glow(srgb(1, 0.55, 0.12)));
  marker.rotation.order = "YXZ";
  scene.add(marker);
  const smoke = Array.from({ length: 9 }, (_, i) => {
    const puff = new THREE.Mesh(sphere, new THREE.MeshStandardMaterial({ color: srgb(0.25, 0.26, 0.28), transparent: true, opacity: 0.6, depthWrite: false }));
    scene.add(puff);
    return { puff, p: i / 9 };
  });

  // The build preview under the pointer.
  const ghost = new THREE.Mesh(new THREE.BoxGeometry(0.96, 0.04, 0.96), Object.assign(glow(srgb(0.2, 0.9, 0.4), true), { opacity: 0.55 }));
  ghost.visible = false;
  scene.add(ghost);

  const badge = document.createElement("div");
  badge.className = "badge";
  badge.innerHTML = '<div class="nex">NEX</div><div class="population"></div>';
  container.append(badge);
  const population = badge.querySelector(".population");

  const fx = { bit: new THREE.BoxGeometry(0.08, 0.08, 0.08), ring: new THREE.RingGeometry(0.55, 0.7, 40), packet: glow(srgb(0.55, 0.93, 1)) };
  const packets = [];
  /** Particles and rings that fade out. */
  const fading = [];
  const growing = [];
  const placements = new Map();
  let homesBuilt = 0;
  let loaded = false;
  let shake = 0;
  const focus = new THREE.Vector3();
  const square = (lvl) => {
    const c = SQUARES[levels[lvl].district];
    return tile(c.x, c.z);
  };

  /** Keeps the city framed in its area, focused on the shift. */
  function frameCamera(dt, t) {
    const [w, h] = [Math.max(container.clientWidth, 1), Math.max(container.clientHeight, 1)];
    const size = renderer.getSize(new THREE.Vector2());
    if (size.x !== w || size.y !== h) renderer.setSize(w, h);
    const [spanW, spanH] = innerWidth >= NARROW ? [15, 10] : [12, 8];
    const unitsPerPx = Math.max(spanW / w, spanH / h);
    Object.assign(camera, { left: (-w / 2) * unitsPerPx, right: (w / 2) * unitsPerPx, top: (h / 2) * unitsPerPx, bottom: (-h / 2) * unitsPerPx });
    camera.updateProjectionMatrix();
    const s = square(game.lvl);
    const service = tile(SERVICES[game.lvl].x, SERVICES[game.lvl].z);
    focus.lerp(s.clone().add(service.sub(s).multiplyScalar(0.35)), 1 - Math.exp(-dt * 3));
    const jolt = new THREE.Vector3(Math.sin(t * 91), Math.sin(t * 77), Math.cos(t * 83)).multiplyScalar(shake * 0.25);
    shake = Math.max(shake - dt * 1.5, 0);
    const look = focus.clone().add(jolt);
    camera.position.copy(look).add(new THREE.Vector3(20, 18, 20));
    camera.lookAt(look);
    sun.position.copy(focus).add(new THREE.Vector3(-6, 14, 8));
    sun.target.position.copy(focus);
  }

  /** Moves requests along the road; on arrival they are scored, with a ring, sparks and a jolt on failure. */
  function movePackets(dt) {
    for (const p of [...packets]) {
      p.d += dt * 6;
      const [a, b] = [p.path[0].distanceTo(p.path[1]), p.path[1].distanceTo(p.path[2])];
      if (p.d < a + b) {
        const at = p.d < a ? p.path[0].clone().lerp(p.path[1], p.d / a) : p.path[1].clone().lerp(p.path[2], (p.d - a) / b);
        p.mesh.position.copy(at).add(new THREE.Vector3(0, Math.abs(Math.sin(p.d * 2)) * 0.15, 0));
        continue;
      }
      packets.splice(packets.indexOf(p), 1);
      remove(p.mesh);
      const ok = p.row.outcome.ok;
      const end = p.path[2].clone().setY(0.08);
      const ring = new THREE.Mesh(fx.ring, glow(ok ? srgb(0.24, 0.86, 0.52) : srgb(1, 0.3, 0.24), true));
      ring.position.copy(end);
      ring.rotation.x = -Math.PI / 2;
      scene.add(ring);
      fading.push({ mesh: ring, life: 0.7, max: 0.7, ring: true });
      if (!ok) {
        shake = 0.6;
        sound("fail");
        for (let i = 0; i < 16; i++) {
          const angle = i * 2.4;
          const color = [srgb(1, 0.3, 0.24), srgb(1, 0.62, 0.1), srgb(1, 0.82, 0.25)][i % 3];
          const bit = new THREE.Mesh(fx.bit, glow(color, true));
          bit.position.copy(end).add(new THREE.Vector3(0, 0.3, 0));
          scene.add(bit);
          const vel = new THREE.Vector3(Math.cos(angle) * 1.2, 2.5 + (i % 4) * 0.4, Math.sin(angle) * 1.2);
          fading.push({ mesh: bit, life: 1, max: 1, vel, ring: false });
        }
      }
      onArrived(p.row, p.case);
    }
  }

  function fade(dt) {
    for (const f of [...fading]) {
      f.life -= dt;
      if (f.life <= 0) {
        fading.splice(fading.indexOf(f), 1);
        remove(f.mesh);
        f.mesh.material.dispose();
        continue;
      }
      const k = f.life / f.max;
      f.mesh.material.opacity = k;
      if (f.ring) {
        f.mesh.scale.setScalar(1 + (1 - k) * 0.8);
      } else {
        f.vel.y -= 9 * dt;
        f.mesh.position.addScaledVector(f.vel, dt);
        f.mesh.rotation.y += dt * 6;
      }
    }
  }

  /** Smoke and a bobbing marker over the service on shift until it is fixed; beacons on fixed ones. */
  function brokenService(dt, t) {
    const broken = game.phase !== "won";
    const base = top(game.lvl);
    marker.visible = broken;
    marker.position.copy(base).add(new THREE.Vector3(0, 0.75 + Math.sin(t * 3) * 0.12, 0));
    marker.rotation.set(Math.PI, t * 1.5, 0);
    for (const s of smoke) {
      s.p = (s.p + dt * 0.35) % 1;
      const p = s.p;
      s.puff.visible = broken;
      s.puff.position.copy(base).add(new THREE.Vector3(0.15 + p * 0.5 + Math.sin(p * 9) * 0.1, p * 1.6, Math.cos(p * 7) * 0.1));
      s.puff.scale.setScalar(0.12 + p * 0.3);
      s.puff.material.opacity = 0.65 * (1 - p);
    }
    beacons.forEach((b, i) => (b.visible = game.stars[i] > 0));
  }

  function grow(dt) {
    for (const g of [...growing]) {
      g.t += dt * 2.5;
      const k = Math.min(Math.max(g.t, 0), 1);
      // Overshoot a little, then settle.
      g.obj.scale.setScalar(Math.max(k * (1 + 0.3 * Math.sin(k * Math.PI)) * g.scale, 0.001));
      if (g.t >= 1) {
        g.obj.scale.setScalar(g.scale);
        growing.splice(growing.indexOf(g), 1);
      }
    }
  }

  const project = new THREE.Vector3();
  function labels() {
    // Small screens show only the service on shift.
    const narrow = innerWidth < NARROW;
    const [w, h] = [container.clientWidth, container.clientHeight];
    for (const tag of tags) {
      const current = tag.service === game.lvl;
      tag.el.hidden = narrow && !current;
      if (tag.el.hidden) continue;
      const lift = current && game.phase !== "won" ? 1 : 0;
      project.copy(tag.at).add(new THREE.Vector3(0, lift, 0)).project(camera);
      tag.el.style.transform = `translate(${((project.x + 1) / 2) * w}px, ${((1 - project.y) / 2) * h}px) translate(-50%, -100%)`;
      if (tag.service === null) continue;
      const i = tag.service;
      const [prefix, kind] =
        current && game.phase !== "won" ? ["⚠ ", "warn"]
        : game.stars[i] > 0 ? ["✓ ", "fixed"]
        : districts[levels[i].district].pro && !game.pro ? ["Pro · ", "pro"]
        : ["", ""];
      const shown = `${kind}|${prefix}${tag.text}`;
      if (tag.shown !== shown) {
        tag.shown = shown;
        tag.el.textContent = prefix + tag.text;
        tag.el.dataset.kind = kind;
      }
    }
  }

  /** Boats bob and some circle; cars drive to the end of their road and back, keeping to the right. */
  function trafficLife(dt, t) {
    for (const { obj, at, heading, radius } of boats) {
      const angle = t * 0.12 + heading;
      obj.position.set(at.x + Math.cos(angle) * radius, at.y + Math.sin(t * 1.6 + at.x) * 0.03, at.z + Math.sin(angle) * radius);
      obj.rotation.set(0, radius > 0 ? -angle : heading, Math.sin(t * 1.3 + at.z) * 0.04);
    }
    for (const car of cars) {
      const length = Math.max(car.from.distanceTo(car.to), 0.1);
      car.k = (car.k + (dt * 1.2) / length) % 2;
      const [from, to, k] = car.k < 1 ? [car.from, car.to, car.k] : [car.to, car.from, car.k - 1];
      const dir = to.clone().sub(from).normalize();
      const right = new THREE.Vector3(-dir.z, 0, dir.x).multiplyScalar(0.18);
      car.obj.position.copy(from).lerp(to, k).add(right).add(new THREE.Vector3(0, 0.11, 0));
      car.obj.rotation.y = Math.atan2(dir.x, dir.z);
    }
  }

  // Build mode: a ghost tile follows the pointer, green where the tool can act; a press acts.
  let pointer = null;
  const raycaster = new THREE.Raycaster();
  /** The tile under a pointer event's position. */
  function tileAt(ev) {
    const r = renderer.domElement.getBoundingClientRect();
    raycaster.setFromCamera(new THREE.Vector2(((ev.clientX - r.left) / r.width) * 2 - 1, -((ev.clientY - r.top) / r.height) * 2 + 1), camera);
    const { origin, direction } = raycaster.ray;
    const t = -origin.y / direction.y;
    return { x: Math.round(origin.x + direction.x * t), z: Math.round(origin.z + direction.z * t) };
  }
  /** What the build tool would do on tile p: whether it can, and the building already there. */
  function buildCheck(p) {
    const d = districtOf(p.x, p.z);
    const unlocked = d >= 0 && (!districts[d].pro || game.pro);
    const occupied = game.city.findIndex((c) => c.x === p.x && c.z === p.z);
    const ok = game.tool === "remove" ? occupied >= 0 : land.has(key(p.x, p.z)) && unlocked && occupied < 0 && BUILDINGS[game.tool].cost <= game.starsLeft();
    return { ok, occupied };
  }
  const canvas = renderer.domElement;
  canvas.addEventListener("pointermove", (ev) => (pointer = ev.pointerType === "mouse" ? tileAt(ev) : null));
  canvas.addEventListener("pointerleave", () => (pointer = null));
  canvas.addEventListener("pointerdown", (ev) => {
    if (!game.building || !ev.isPrimary || ev.button !== 0) return;
    const p = tileAt(ev);
    const { ok, occupied } = buildCheck(p);
    if (!ok) return;
    if (game.tool === "remove") game.city.splice(occupied, 1);
    else game.city.push({ x: p.x, z: p.z, building: game.tool });
    sound("deploy");
    onBuilt();
  });
  function preview() {
    const p = game.building ? pointer : null;
    if (!p) return (ghost.visible = false);
    const { ok, occupied } = buildCheck(p);
    ghost.visible = land.has(key(p.x, p.z)) || occupied >= 0;
    ghost.position.copy(tile(p.x, p.z)).setY(0.08);
    ghost.material.color.copy(ok ? srgb(0.2, 0.9, 0.4) : srgb(0.95, 0.25, 0.2));
  }

  return {
    /** A request leaves the square, already answered by the live code. */
    dispatch(row, c) {
      const service = SERVICES[game.lvl];
      const [s, r] = [tile(service.x, service.z), tile(service.road.x, service.road.z)];
      const lift = new THREE.Vector3(0, 0.25, 0);
      const start = square(game.lvl).add(lift);
      const mesh = new THREE.Mesh(sphere, fx.packet);
      mesh.position.copy(start);
      mesh.scale.setScalar(0.12);
      scene.add(mesh);
      packets.push({ mesh, path: [start, r.clone().add(lift), r.clone().lerp(s, 0.5).add(lift)], d: 0, row, case: c });
    },

    /** Brings the city up to date with the game: homes for fixed services, the player's buildings. */
    sync() {
      let n = 0;
      for (const plot of plots) {
        if (plot.built || game.stars[plot.lvl] === 0) continue;
        const pick = Math.abs(plot.x * 7 + plot.z * 13);
        const homes = HOMES[levels[plot.lvl].district];
        const home = homes[pick % homes.length];
        const start = loaded ? -0.25 * n - 0.6 : 1;
        const obj = place(spawn(home.path), home, tile(plot.x, plot.z), (pick % 4) * (Math.PI / 2));
        obj.scale.setScalar(Math.max(Math.min(Math.max(start, 0), 1) * home.scale, 0.001));
        growing.push({ obj, t: start, scale: home.scale });
        plot.built = true;
        homesBuilt++;
        n++;
      }
      if (n > 0 && loaded) sound("fixed");
      loaded = true;

      for (const [k, obj] of placements) {
        if (!game.city.some((c) => key(c.x, c.z) === k)) {
          remove(obj);
          placements.delete(k);
        }
      }
      for (const c of game.city) {
        const k = key(c.x, c.z);
        if (placements.has(k)) continue;
        // Clear the trees or container, then build facing the district's nearest road.
        const things = land.get(k);
        if (things?.length) {
          things.splice(0).forEach(remove);
          spawn("grass").position.copy(tile(c.x, c.z));
        }
        const sq = SQUARES[districtOf(c.x, c.z)] ?? { x: 0, z: 0 };
        const [dx, dz] = [sq.x - c.x, sq.z - c.z];
        const [faceX, faceZ] = Math.abs(dx) < Math.abs(dz) ? [Math.sign(dx), 0] : [0, Math.sign(dz)];
        const look = CATALOGUE[c.building];
        placements.set(k, place(spawn(look.path), look, tile(c.x, c.z), Math.atan2(faceX, faceZ)));
      }

      population.textContent = `City of Nex · ${districts[levels[game.lvl].district].name} · population ${120 + homesBuilt * 40 + people(game.city)}`;
    },

    frame(dt, t) {
      frameCamera(dt, t);
      movePackets(dt);
      fade(dt);
      brokenService(dt, t);
      grow(dt);
      trafficLife(dt, t);
      preview();
      renderer.render(scene, camera);
      labels();
    },
  };
}
