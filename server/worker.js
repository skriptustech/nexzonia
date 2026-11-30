// The Nexzonia game server: a Cloudflare Worker in front of the game's static files.
// Requests to /api/* land here: sign-in with Google or GitHub, cloud saves, and the Pro pass
// (Stripe Checkout, the Stripe billing portal and Stripe's webhook). Everything else is a
// static file served by Cloudflare without running this code.

import { affordable } from "../game/buildings.js";
import { cookie, hex, isPro, mergeStars, sha256Hex, stripeSignatureOk } from "./rules.js";

const SESSION_COOKIE = "nex_session";
const STATE_COOKIE = "nex_oauth_state";
const SESSION_SECONDS = 60 * 24 * 3600;

const PROVIDERS = {
  google: {
    secretPrefix: "GOOGLE",
    authorizeUrl: "https://accounts.google.com/o/oauth2/v2/auth",
    tokenUrl: "https://oauth2.googleapis.com/token",
    profileUrl: "https://openidconnect.googleapis.com/v1/userinfo",
    scope: "openid email profile",
    /** [id, name, email] from the profile. */
    who: (p) => [str(p.sub), str(p.name), str(p.email)],
  },
  github: {
    secretPrefix: "GITHUB",
    authorizeUrl: "https://github.com/login/oauth/authorize",
    tokenUrl: "https://github.com/login/oauth/access_token",
    profileUrl: "https://api.github.com/user",
    scope: "read:user",
    who: (p) => [Number.isInteger(p.id) ? String(p.id) : null, str(p.name) ?? str(p.login), null],
  },
};

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    const { origin, pathname: path } = url;
    // Session cookies are SameSite=Lax; writes must also come from this site (Stripe's webhook is signed instead).
    const write = req.method !== "GET" && req.method !== "HEAD";
    if (write && path !== "/api/stripe/webhook" && req.headers.get("Origin") !== origin) {
      return text("Cross-site request refused", 403);
    }
    const auth = path.match(/^\/api\/auth\/(google|github)\/(start|callback)$/);
    try {
      // Sign-in routes are keyed without a leading slash so no real path can match them.
      switch (auth ? `${req.method} auth ${auth[2]}` : `${req.method} ${path}`) {
        case "GET /api/me": return await me(req, env);
        case "GET auth start": return startSignIn(auth[1], env, origin);
        case "GET auth callback": return await finishSignIn(auth[1], req, env, url);
        case "POST /api/auth/logout": return await logout(req, env);
        case "GET /api/progress": return await getProgress(req, env);
        case "PUT /api/progress": return await putProgress(req, env);
        case "GET /api/pro/plans": return await plans(env);
        case "POST /api/pro/checkout": return await checkout(req, env, origin);
        case "POST /api/pro/portal": return await portal(req, env, origin);
        case "POST /api/stripe/webhook": return await stripeWebhook(req, env);
        default: return text("Not found", 404);
      }
    } catch (e) {
      console.error(`${path}: ${e}`);
      return text("Something went wrong on the server", 500);
    }
  },
};

const text = (body, status = 200) => new Response(body, { status });
const str = (v) => (typeof v === "string" ? v : null);
const now = () => Math.floor(Date.now() / 1000);
const randomToken = () => hex(crypto.getRandomValues(new Uint8Array(32)));

function secret(env, name) {
  if (typeof env[name] !== "string") throw new Error(`missing secret ${name}`);
  return env[name];
}

function sessionCookie(value, maxAge) {
  return `${SESSION_COOKIE}=${value}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=${maxAge}`;
}

function redirect(location, cookies = []) {
  const headers = new Headers({ Location: location });
  for (const c of cookies) headers.append("Set-Cookie", c);
  return new Response(null, { status: 302, headers });
}

async function currentUser(req, env) {
  const token = cookie(req.headers.get("Cookie") ?? "", SESSION_COOKIE);
  if (token === null) return null;
  return env.DB.prepare(
    `SELECT u.id, u.name, u.stripe_customer, u.pro_status FROM sessions s JOIN users u ON u.id = s.user_id
     WHERE s.token_hash = ?1 AND s.expires_at > ?2`,
  )
    .bind(await sha256Hex(token), now())
    .first();
}

async function me(req, env) {
  const u = await currentUser(req, env);
  return Response.json(
    u ? { signedIn: true, name: u.name, pro: isPro(u.pro_status), billing: u.stripe_customer !== null } : { signedIn: false, pro: false },
  );
}

function startSignIn(slug, env, origin) {
  const p = PROVIDERS[slug];
  const state = randomToken();
  const url = new URL(p.authorizeUrl);
  url.search = new URLSearchParams({
    client_id: secret(env, `${p.secretPrefix}_CLIENT_ID`),
    redirect_uri: `${origin}/api/auth/${slug}/callback`,
    response_type: "code",
    scope: p.scope,
    state,
  });
  return redirect(url.href, [`${STATE_COOKIE}=${state}; Path=/api/auth; HttpOnly; Secure; SameSite=Lax; Max-Age=600`]);
}

async function finishSignIn(slug, req, env, url) {
  const p = PROVIDERS[slug];
  const failed = () => redirect("/account?error=signin");
  const [code, state] = [url.searchParams.get("code"), url.searchParams.get("state")];
  if (code === null || state === null || cookie(req.headers.get("Cookie") ?? "", STATE_COOKIE) !== state) return failed();

  const form = new URLSearchParams({
    client_id: secret(env, `${p.secretPrefix}_CLIENT_ID`),
    client_secret: secret(env, `${p.secretPrefix}_CLIENT_SECRET`),
    code,
    redirect_uri: `${url.origin}/api/auth/${slug}/callback`,
    grant_type: "authorization_code",
  });
  const [, token] = await call("POST", p.tokenUrl, { "Content-Type": "application/x-www-form-urlencoded" }, form.toString());
  const access = str(token?.access_token);
  if (access === null) return failed();
  const [status, profile] = await call("GET", p.profileUrl, { Authorization: `Bearer ${access}` });
  if (status !== 200 || profile === null) return failed();
  const [id, name, email] = p.who(profile);
  if (id === null) return failed();

  const userId = await env.DB.prepare(
    `INSERT INTO users (provider, provider_id, name, email, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
     ON CONFLICT (provider, provider_id) DO UPDATE SET name = excluded.name, email = coalesce(excluded.email, users.email)
     RETURNING id`,
  )
    .bind(slug, id, name ?? "Engineer", email, now())
    .first("id");
  if (userId === null) return failed();
  const session = randomToken();
  await env.DB.prepare("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)")
    .bind(await sha256Hex(session), userId, now() + SESSION_SECONDS)
    .run();
  return redirect("/account", [
    sessionCookie(session, SESSION_SECONDS),
    `${STATE_COOKIE}=; Path=/api/auth; HttpOnly; Secure; SameSite=Lax; Max-Age=0`,
  ]);
}

async function logout(req, env) {
  const token = cookie(req.headers.get("Cookie") ?? "", SESSION_COOKIE);
  if (token !== null) await env.DB.prepare("DELETE FROM sessions WHERE token_hash = ?1").bind(await sha256Hex(token)).run();
  return Response.json({ ok: true }, { headers: { "Set-Cookie": sessionCookie("", 0) } });
}

async function saved(env, userId) {
  return (await env.DB.prepare("SELECT stars, city FROM progress WHERE user_id = ?1").bind(userId).first()) ?? { stars: "", city: "" };
}

async function getProgress(req, env) {
  const user = await currentUser(req, env);
  if (!user) return text("Sign in first", 401);
  const { stars, city } = await saved(env, user.id);
  return Response.json({ stars, city });
}

/**
 * Saves never lose stars: the server keeps the best of what it has and what it's sent. A sent
 * city replaces the saved one only if those stars could have paid for it.
 */
async function putProgress(req, env) {
  const user = await currentUser(req, env);
  if (!user) return text("Sign in first", 401);
  const body = await req.json();
  const sent = str(body?.stars);
  if (sent === null || sent.length > 512) return text('Expected {"stars": "3,2,0"}', 400);
  const old = await saved(env, user.id);
  const stars = mergeStars(old.stars, sent);
  const city = typeof body.city === "string" && affordable(stars, body.city) ? body.city : old.city;
  await env.DB.prepare(
    `INSERT INTO progress (user_id, stars, city, updated_at) VALUES (?1, ?2, ?3, ?4)
     ON CONFLICT (user_id) DO UPDATE SET stars = excluded.stars, city = excluded.city, updated_at = excluded.updated_at`,
  )
    .bind(user.id, stars, city, now())
    .run();
  return Response.json({ stars, city });
}

/** The two Pro prices, read from Stripe so the page always shows what Checkout will charge. */
async function plans(env) {
  const out = {};
  for (const [plan, name] of [["monthly", "STRIPE_PRICE_MONTHLY"], ["yearly", "STRIPE_PRICE_YEARLY"]]) {
    const price = await stripe(env, "GET", `prices/${secret(env, name)}`);
    out[plan] = { amount: price.unit_amount, currency: price.currency };
  }
  return Response.json(out);
}

async function checkout(req, env, origin) {
  const user = await currentUser(req, env);
  if (!user) return text("Sign in first", 401);
  const body = await req.json();
  const name = body?.plan === "monthly" ? "STRIPE_PRICE_MONTHLY" : body?.plan === "yearly" ? "STRIPE_PRICE_YEARLY" : null;
  if (!name) return text("Unknown plan", 400);
  const id = String(user.id);
  const form = new URLSearchParams({
    mode: "subscription",
    "line_items[0][price]": secret(env, name),
    "line_items[0][quantity]": "1",
    success_url: `${origin}/account?pro=welcome`,
    cancel_url: `${origin}/account`,
    client_reference_id: id,
    "subscription_data[metadata][user_id]": id,
    allow_promotion_codes: "true",
  });
  if (user.stripe_customer !== null) form.append("customer", user.stripe_customer);
  const session = await stripe(env, "POST", "checkout/sessions", form.toString());
  return Response.json({ url: session.url });
}

async function portal(req, env, origin) {
  const user = await currentUser(req, env);
  if (!user) return text("Sign in first", 401);
  if (user.stripe_customer === null) return text("No subscription yet", 400);
  const form = new URLSearchParams({ customer: user.stripe_customer, return_url: `${origin}/account` });
  const session = await stripe(env, "POST", "billing_portal/sessions", form.toString());
  return Response.json({ url: session.url });
}

/** Stripe tells us about payments here; only signed events change anything. */
async function stripeWebhook(req, env) {
  const payload = await req.text();
  const signature = req.headers.get("Stripe-Signature") ?? "";
  if (!(await stripeSignatureOk(payload, signature, secret(env, "STRIPE_WEBHOOK_SECRET"), now()))) return text("Bad signature", 400);
  const event = JSON.parse(payload);
  const object = event?.data?.object ?? {};
  const userId = (v) => (typeof v === "string" && /^[+-]?\d+$/.test(v) ? Number(v) : null);
  switch (event?.type) {
    case "checkout.session.completed": {
      const [user, customer] = [userId(object.client_reference_id), str(object.customer)];
      if (user !== null && customer !== null) {
        await env.DB.prepare("UPDATE users SET stripe_customer = ?1 WHERE id = ?2").bind(customer, user).run();
      }
      break;
    }
    case "customer.subscription.created":
    case "customer.subscription.updated":
    case "customer.subscription.deleted": {
      const [user, status, customer] = [userId(object.metadata?.user_id), str(object.status), str(object.customer)];
      if (user !== null && status !== null && customer !== null) {
        await env.DB.prepare("UPDATE users SET pro_status = ?1, stripe_customer = ?2 WHERE id = ?3").bind(status, customer, user).run();
      }
      break;
    }
  }
  return text("ok");
}

async function stripe(env, method, path, form) {
  const [status, body] = await call(method, `https://api.stripe.com/v1/${path}`, {
    Authorization: `Bearer ${secret(env, "STRIPE_SECRET_KEY")}`,
    "Content-Type": "application/x-www-form-urlencoded",
  }, form);
  if (status >= 300) throw new Error(`Stripe ${path} answered ${status}: ${body?.error?.message}`);
  return body;
}

/** One outgoing HTTPS request; answers are JSON, or null (GitHub needs Accept and a User-Agent). */
async function call(method, url, headers, body) {
  const res = await fetch(url, { method, headers: { Accept: "application/json", "User-Agent": "nexzonia", ...headers }, body });
  return [res.status, await res.json().catch(() => null)];
}
