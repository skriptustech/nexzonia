// Building Nex with stars: what can be built, what it costs, and the saved layout. The game
// spends stars here and the server (server/worker.js) checks no one spends more than they earned.

/** `id` is the stable name used in saves; never rename one. `people` adds to the population. */
export const BUILDINGS = [
  { id: "tree", name: "Park tree", cost: 1, people: 0 },
  { id: "house", name: "House", cost: 2, people: 40 },
  { id: "shop", name: "Corner shop", cost: 3, people: 60 },
  { id: "windmill", name: "Wind turbine", cost: 3, people: 0 },
  { id: "water", name: "Water tower", cost: 4, people: 0 },
  { id: "tower", name: "Office tower", cost: 6, people: 200 },
];

/** More than any island holds; keeps saves small. */
const MAX_PLACED = 400;
const MAX_COORD = 256;
const INT = /^[+-]?\d+$/;

/**
 * Reads a saved layout, "x:z:id;x:z:id", into [{ x, z, building }] where building indexes
 * BUILDINGS. Malformed saves, unknown buildings and two buildings on one tile are refused as a
 * whole (null).
 */
export function parse(s) {
  const city = [];
  for (const part of s.split(";").filter((p) => p !== "")) {
    const fields = part.split(":");
    if (fields.length !== 3 || !INT.test(fields[0]) || !INT.test(fields[1])) return null;
    const [x, z] = [Number(fields[0]), Number(fields[1])];
    const building = BUILDINGS.findIndex((b) => b.id === fields[2]);
    if (building < 0 || Math.abs(x) > MAX_COORD || Math.abs(z) > MAX_COORD) return null;
    if (city.some((p) => p.x === x && p.z === z)) return null;
    city.push({ x, z, building });
  }
  return city.length <= MAX_PLACED ? city : null;
}

export function format(city) {
  return city.map((p) => `${p.x}:${p.z}:${BUILDINGS[p.building].id}`).join(";");
}

/** Stars earned, from a saved "3,2,0" list. */
export function earned(stars) {
  return stars
    .split(",")
    .map((s) => s.trim())
    .filter((s) => /^\+?\d+$/.test(s))
    .reduce((sum, s) => sum + Math.min(Number(s), 3), 0);
}

export function spent(city) {
  return city.reduce((sum, p) => sum + BUILDINGS[p.building].cost, 0);
}

export function people(city) {
  return city.reduce((sum, p) => sum + BUILDINGS[p.building].people, 0);
}

/** A layout a player with these stars could have built. */
export function affordable(stars, city) {
  const c = parse(city);
  return c !== null && spent(c) <= earned(stars);
}
