//! The Nexzonia game server: a Cloudflare Worker in front of the game's static files.
//! Requests to /api/* land here: sign-in with Google or GitHub, cloud saves, and the Pro pass
//! (Stripe Checkout, the Stripe billing portal and Stripe's webhook). Everything else is a
//! static file served by Cloudflare without running this code.

pub mod rules;

use rules::{cookie, is_pro, merge_stars, sha256_hex, stripe_signature_ok};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{wasm_bindgen::JsValue, *};

const SESSION_COOKIE: &str = "nex_session";
const STATE_COOKIE: &str = "nex_oauth_state";
const SESSION_SECONDS: u64 = 60 * 24 * 3600;

#[derive(Clone, Copy)]
enum Provider {
    Google,
    GitHub,
}

impl Provider {
    fn slug(self) -> &'static str {
        match self {
            Provider::Google => "google",
            Provider::GitHub => "github",
        }
    }
    fn secret_prefix(self) -> &'static str {
        match self {
            Provider::Google => "GOOGLE",
            Provider::GitHub => "GITHUB",
        }
    }
    fn authorize_url(self) -> &'static str {
        match self {
            Provider::Google => "https://accounts.google.com/o/oauth2/v2/auth",
            Provider::GitHub => "https://github.com/login/oauth/authorize",
        }
    }
    fn token_url(self) -> &'static str {
        match self {
            Provider::Google => "https://oauth2.googleapis.com/token",
            Provider::GitHub => "https://github.com/login/oauth/access_token",
        }
    }
    fn profile_url(self) -> &'static str {
        match self {
            Provider::Google => "https://openidconnect.googleapis.com/v1/userinfo",
            Provider::GitHub => "https://api.github.com/user",
        }
    }
    fn scope(self) -> &'static str {
        match self {
            Provider::Google => "openid email profile",
            Provider::GitHub => "read:user",
        }
    }
}

#[derive(Deserialize)]
struct User {
    id: i64,
    name: String,
    stripe_customer: Option<String>,
    pro_status: Option<String>,
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let origin = url.origin().ascii_serialization();
    let path = url.path().to_string();
    let method = req.method();
    // Session cookies are SameSite=Lax; writes must also come from this site (Stripe's webhook is signed instead).
    let write = !matches!(method, Method::Get | Method::Head);
    if write && path != "/api/stripe/webhook" && req.headers().get("Origin")?.as_deref() != Some(origin.as_str()) {
        return Response::error("Cross-site request refused", 403);
    }
    let result = match (method, path.as_str()) {
        (Method::Get, "/api/me") => me(&req, &env).await,
        (Method::Get, "/api/auth/google/start") => start_sign_in(Provider::Google, &env, &origin),
        (Method::Get, "/api/auth/github/start") => start_sign_in(Provider::GitHub, &env, &origin),
        (Method::Get, "/api/auth/google/callback") => finish_sign_in(Provider::Google, &req, &env, &url, &origin).await,
        (Method::Get, "/api/auth/github/callback") => finish_sign_in(Provider::GitHub, &req, &env, &url, &origin).await,
        (Method::Post, "/api/auth/logout") => logout(&req, &env).await,
        (Method::Get, "/api/progress") => get_progress(&req, &env).await,
        (Method::Put, "/api/progress") => put_progress(&mut req, &env).await,
        (Method::Get, "/api/pro/plans") => plans(&env).await,
        (Method::Post, "/api/pro/checkout") => checkout(&mut req, &env, &origin).await,
        (Method::Post, "/api/pro/portal") => portal(&req, &env, &origin).await,
        (Method::Post, "/api/stripe/webhook") => stripe_webhook(&mut req, &env).await,
        _ => Response::error("Not found", 404),
    };
    result.or_else(|e| {
        console_error!("{path}: {e}");
        Response::error("Something went wrong on the server", 500)
    })
}

fn now() -> u64 {
    Date::now().as_millis() / 1000
}

fn random_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|e| Error::RustError(e.to_string()))?;
    Ok(rules::hex(&bytes))
}

fn secret(env: &Env, name: &str) -> Result<String> {
    Ok(env.secret(name)?.to_string())
}

fn session_cookie(value: &str, max_age: u64) -> String {
    format!("{SESSION_COOKIE}={value}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={max_age}")
}

/// A redirect that can also set cookies (`Response::redirect` has immutable headers).
fn redirect(location: &str, cookies: &[String]) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Location", location)?;
    for c in cookies {
        headers.append("Set-Cookie", c)?;
    }
    Ok(Response::empty()?.with_status(302).with_headers(headers))
}

async fn current_user(req: &Request, env: &Env) -> Result<Option<User>> {
    let header = req.headers().get("Cookie")?.unwrap_or_default();
    let Some(token) = cookie(&header, SESSION_COOKIE) else { return Ok(None) };
    env.d1("DB")?
        .prepare(
            "SELECT u.id, u.name, u.stripe_customer, u.pro_status FROM sessions s JOIN users u ON u.id = s.user_id \
             WHERE s.token_hash = ?1 AND s.expires_at > ?2",
        )
        .bind(&[sha256_hex(token).into(), (now() as f64).into()])?
        .first::<User>(None)
        .await
}

async fn me(req: &Request, env: &Env) -> Result<Response> {
    Response::from_json(&match current_user(req, env).await? {
        Some(u) => json!({
            "signedIn": true,
            "name": u.name,
            "pro": is_pro(u.pro_status.as_deref()),
            "billing": u.stripe_customer.is_some(),
        }),
        None => json!({ "signedIn": false, "pro": false }),
    })
}

fn start_sign_in(p: Provider, env: &Env, origin: &str) -> Result<Response> {
    let state = random_token()?;
    let mut url = Url::parse(p.authorize_url())?;
    url.query_pairs_mut()
        .append_pair("client_id", &secret(env, &format!("{}_CLIENT_ID", p.secret_prefix()))?)
        .append_pair("redirect_uri", &format!("{origin}/api/auth/{}/callback", p.slug()))
        .append_pair("response_type", "code")
        .append_pair("scope", p.scope())
        .append_pair("state", &state);
    redirect(url.as_str(), &[format!("{STATE_COOKIE}={state}; Path=/api/auth; HttpOnly; Secure; SameSite=Lax; Max-Age=600")])
}

async fn finish_sign_in(p: Provider, req: &Request, env: &Env, url: &Url, origin: &str) -> Result<Response> {
    let param = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
    let header = req.headers().get("Cookie")?.unwrap_or_default();
    let (Some(code), Some(state)) = (param("code"), param("state")) else { return redirect("/account?error=signin", &[]) };
    if cookie(&header, STATE_COOKIE) != Some(state.as_str()) {
        return redirect("/account?error=signin", &[]);
    }

    let prefix = p.secret_prefix();
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", &secret(env, &format!("{prefix}_CLIENT_ID"))?)
        .append_pair("client_secret", &secret(env, &format!("{prefix}_CLIENT_SECRET"))?)
        .append_pair("code", &code)
        .append_pair("redirect_uri", &format!("{origin}/api/auth/{}/callback", p.slug()))
        .append_pair("grant_type", "authorization_code")
        .finish();
    let (_, token) = call(Method::Post, p.token_url(), &[("Content-Type", "application/x-www-form-urlencoded")], Some(form)).await?;
    let Some(access) = token["access_token"].as_str() else { return redirect("/account?error=signin", &[]) };
    let (status, profile) = call(Method::Get, p.profile_url(), &[("Authorization", &format!("Bearer {access}"))], None).await?;
    if status != 200 {
        return redirect("/account?error=signin", &[]);
    }
    let (id, name, email) = match p {
        Provider::Google => (profile["sub"].as_str().map(str::to_string), profile["name"].as_str(), profile["email"].as_str()),
        Provider::GitHub => (profile["id"].as_i64().map(|i| i.to_string()), profile["name"].as_str().or(profile["login"].as_str()), None),
    };
    let Some(id) = id else { return redirect("/account?error=signin", &[]) };
    let email: JsValue = email.map(JsValue::from).unwrap_or(JsValue::NULL);

    let db = env.d1("DB")?;
    let user_id: Option<i64> = db
        .prepare(
            "INSERT INTO users (provider, provider_id, name, email, created_at) VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (provider, provider_id) DO UPDATE SET name = excluded.name, email = coalesce(excluded.email, users.email) \
             RETURNING id",
        )
        .bind(&[p.slug().into(), id.into(), name.unwrap_or("Engineer").into(), email, (now() as f64).into()])?
        .first(Some("id"))
        .await?;
    let Some(user_id) = user_id else { return redirect("/account?error=signin", &[]) };
    let session = random_token()?;
    db.prepare("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)")
        .bind(&[sha256_hex(&session).into(), (user_id as f64).into(), ((now() + SESSION_SECONDS) as f64).into()])?
        .run()
        .await?;
    redirect(
        "/account",
        &[session_cookie(&session, SESSION_SECONDS), format!("{STATE_COOKIE}=; Path=/api/auth; HttpOnly; Secure; SameSite=Lax; Max-Age=0")],
    )
}

async fn logout(req: &Request, env: &Env) -> Result<Response> {
    let header = req.headers().get("Cookie")?.unwrap_or_default();
    if let Some(token) = cookie(&header, SESSION_COOKIE) {
        env.d1("DB")?.prepare("DELETE FROM sessions WHERE token_hash = ?1").bind(&[sha256_hex(token).into()])?.run().await?;
    }
    let headers = Headers::new();
    headers.set("Set-Cookie", &session_cookie("", 0))?;
    Ok(Response::from_json(&json!({ "ok": true }))?.with_headers(headers))
}

async fn get_progress(req: &Request, env: &Env) -> Result<Response> {
    let Some(user) = current_user(req, env).await? else { return Response::error("Sign in first", 401) };
    let saved: Option<Saved> = env
        .d1("DB")?
        .prepare("SELECT stars, city FROM progress WHERE user_id = ?1")
        .bind(&[(user.id as f64).into()])?
        .first(None)
        .await?;
    let saved = saved.unwrap_or_default();
    Response::from_json(&json!({ "stars": saved.stars, "city": saved.city }))
}

#[derive(Deserialize, Default)]
struct Saved {
    stars: String,
    city: String,
}

/// Saves never lose stars: the server keeps the best of what it has and what it's sent. A sent
/// city replaces the saved one only if those stars could have paid for it.
async fn put_progress(req: &mut Request, env: &Env) -> Result<Response> {
    let Some(user) = current_user(req, env).await? else { return Response::error("Sign in first", 401) };
    let body: Value = req.json().await?;
    let Some(sent) = body["stars"].as_str().filter(|s| s.len() <= 512) else { return Response::error("Expected {\"stars\": \"3,2,0\"}", 400) };
    let db = env.d1("DB")?;
    let id: JsValue = (user.id as f64).into();
    let saved: Saved = db.prepare("SELECT stars, city FROM progress WHERE user_id = ?1").bind(&[id.clone()])?.first(None).await?.unwrap_or_default();
    let stars = merge_stars(&saved.stars, sent);
    let city = match body["city"].as_str() {
        Some(city) if nex_levels::city::affordable(&stars, city) => city.to_string(),
        _ => saved.city,
    };
    db.prepare(
        "INSERT INTO progress (user_id, stars, city, updated_at) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT (user_id) DO UPDATE SET stars = excluded.stars, city = excluded.city, updated_at = excluded.updated_at",
    )
    .bind(&[id, stars.clone().into(), city.clone().into(), (now() as f64).into()])?
    .run()
    .await?;
    Response::from_json(&json!({ "stars": stars, "city": city }))
}

/// The two Pro prices, read from Stripe so the page always shows what Checkout will charge.
async fn plans(env: &Env) -> Result<Response> {
    let mut out = serde_json::Map::new();
    for (plan, var) in [("monthly", "STRIPE_PRICE_MONTHLY"), ("yearly", "STRIPE_PRICE_YEARLY")] {
        let price = stripe(env, Method::Get, &format!("prices/{}", secret(env, var)?), None).await?;
        out.insert(plan.into(), json!({ "amount": price["unit_amount"], "currency": price["currency"] }));
    }
    Response::from_json(&out)
}

async fn checkout(req: &mut Request, env: &Env, origin: &str) -> Result<Response> {
    let Some(user) = current_user(req, env).await? else { return Response::error("Sign in first", 401) };
    let body: Value = req.json().await?;
    let var = match body["plan"].as_str() {
        Some("monthly") => "STRIPE_PRICE_MONTHLY",
        Some("yearly") => "STRIPE_PRICE_YEARLY",
        _ => return Response::error("Unknown plan", 400),
    };
    let (price, id) = (secret(env, var)?, user.id.to_string());
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    form.append_pair("mode", "subscription")
        .append_pair("line_items[0][price]", &price)
        .append_pair("line_items[0][quantity]", "1")
        .append_pair("success_url", &format!("{origin}/account?pro=welcome"))
        .append_pair("cancel_url", &format!("{origin}/account"))
        .append_pair("client_reference_id", &id)
        .append_pair("subscription_data[metadata][user_id]", &id)
        .append_pair("allow_promotion_codes", "true");
    if let Some(customer) = &user.stripe_customer {
        form.append_pair("customer", customer);
    }
    let session = stripe(env, Method::Post, "checkout/sessions", Some(form.finish())).await?;
    Response::from_json(&json!({ "url": session["url"] }))
}

async fn portal(req: &Request, env: &Env, origin: &str) -> Result<Response> {
    let Some(user) = current_user(req, env).await? else { return Response::error("Sign in first", 401) };
    let Some(customer) = user.stripe_customer else { return Response::error("No subscription yet", 400) };
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("customer", &customer)
        .append_pair("return_url", &format!("{origin}/account"))
        .finish();
    let session = stripe(env, Method::Post, "billing_portal/sessions", Some(form)).await?;
    Response::from_json(&json!({ "url": session["url"] }))
}

/// Stripe tells us about payments here; only signed events change anything.
async fn stripe_webhook(req: &mut Request, env: &Env) -> Result<Response> {
    let payload = req.text().await?;
    let signature = req.headers().get("Stripe-Signature")?.unwrap_or_default();
    if !stripe_signature_ok(&payload, &signature, &secret(env, "STRIPE_WEBHOOK_SECRET")?, now()) {
        return Response::error("Bad signature", 400);
    }
    let event: Value = serde_json::from_str(&payload)?;
    let object = &event["data"]["object"];
    let db = env.d1("DB")?;
    let user_id = |v: &Value| v.as_str().and_then(|s| s.parse::<i64>().ok()).map(|i| JsValue::from(i as f64));
    match event["type"].as_str() {
        Some("checkout.session.completed") => {
            if let (Some(user), Some(customer)) = (user_id(&object["client_reference_id"]), object["customer"].as_str()) {
                db.prepare("UPDATE users SET stripe_customer = ?1 WHERE id = ?2").bind(&[customer.into(), user])?.run().await?;
            }
        }
        Some("customer.subscription.created" | "customer.subscription.updated" | "customer.subscription.deleted") => {
            if let (Some(user), Some(status), Some(customer)) =
                (user_id(&object["metadata"]["user_id"]), object["status"].as_str(), object["customer"].as_str())
            {
                db.prepare("UPDATE users SET pro_status = ?1, stripe_customer = ?2 WHERE id = ?3")
                    .bind(&[status.into(), customer.into(), user])?
                    .run()
                    .await?;
            }
        }
        _ => {}
    }
    Response::ok("ok")
}

async fn stripe(env: &Env, method: Method, path: &str, form: Option<String>) -> Result<Value> {
    let auth = format!("Bearer {}", secret(env, "STRIPE_SECRET_KEY")?);
    let (status, body) =
        call(method, &format!("https://api.stripe.com/v1/{path}"), &[("Authorization", &auth), ("Content-Type", "application/x-www-form-urlencoded")], form)
            .await?;
    if status >= 300 {
        return Err(Error::RustError(format!("Stripe {path} answered {status}: {}", body["error"]["message"])));
    }
    Ok(body)
}

/// One outgoing HTTPS request; answers are JSON (GitHub needs Accept and a User-Agent).
async fn call(method: Method, url: &str, headers: &[(&str, &str)], body: Option<String>) -> Result<(u16, Value)> {
    let h = Headers::new();
    h.set("Accept", "application/json")?;
    h.set("User-Agent", "nexzonia")?;
    for (k, v) in headers {
        h.set(k, v)?;
    }
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(h);
    if let Some(body) = body {
        init.with_body(Some(JsValue::from_str(&body)));
    }
    let mut res = Fetch::Request(Request::new_with_init(url, &init)?).send().await?;
    let status = res.status_code();
    Ok((status, res.json().await.unwrap_or(Value::Null)))
}
