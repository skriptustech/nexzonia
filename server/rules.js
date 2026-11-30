// The server's decisions that need no Cloudflare: tested with `npm test`.

/** How far a Stripe signature's timestamp may be from now, in seconds. */
const STRIPE_TOLERANCE = 300;
const encoder = new TextEncoder();

/** Checks a `Stripe-Signature` header (`t=...,v1=...`) against the raw request body. */
export async function stripeSignatureOk(payload, header, secret, now) {
  let timestamp = null;
  const signatures = [];
  for (const part of header.split(",")) {
    const [k, v] = splitOnce(part.trim(), "=");
    if (k === "t" && /^\d+$/.test(v)) timestamp = Number(v);
    else if (k === "v1") signatures.push(v);
  }
  if (timestamp === null || Math.abs(now - timestamp) > STRIPE_TOLERANCE || secret === "") return false;
  const key = await crypto.subtle.importKey("raw", encoder.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["verify"]);
  const signed = encoder.encode(`${timestamp}.${payload}`);
  for (const s of signatures) {
    const sig = fromHex(s);
    // verify compares in constant time.
    if (sig && (await crypto.subtle.verify("HMAC", key, sig, signed))) return true;
  }
  return false;
}

/**
 * The best stars per level from two saves, e.g. "3,0,1" and "1,2" give "3,2,1".
 * Anything that isn't a star count from 0 to 3 counts as 0.
 */
export function mergeStars(a, b) {
  const parse = (s) =>
    s
      .split(",")
      .filter((x) => x !== "")
      .map((x) => x.trim())
      .map((x) => (/^\+?\d+$/.test(x) && Number(x) <= 3 ? Number(x) : 0));
  const [x, y] = [parse(a), parse(b)];
  return Array.from({ length: Math.max(x.length, y.length) }, (_, i) => Math.max(x[i] ?? 0, y[i] ?? 0)).join(",");
}

/** The value of one cookie from a `Cookie` header, or null. */
export function cookie(header, name) {
  for (const c of header.split(";")) {
    const [k, v] = splitOnce(c.trim(), "=");
    if (v !== undefined && k === name) return v;
  }
  return null;
}

/** Subscription statuses that unlock Pro. Past due keeps Pro while Stripe retries the card. */
export function isPro(status) {
  return status === "active" || status === "trialing" || status === "past_due";
}

export async function sha256Hex(s) {
  return hex(new Uint8Array(await crypto.subtle.digest("SHA-256", encoder.encode(s))));
}

export function hex(bytes) {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

function fromHex(s) {
  if (s.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(s)) return null;
  const bytes = new Uint8Array(s.length / 2);
  for (let i = 0; i < bytes.length; i++) bytes[i] = parseInt(s.slice(2 * i, 2 * i + 2), 16);
  return bytes;
}

function splitOnce(s, sep) {
  const i = s.indexOf(sep);
  return i < 0 ? [s, undefined] : [s.slice(0, i), s.slice(i + 1)];
}
