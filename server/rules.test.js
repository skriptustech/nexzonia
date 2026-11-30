import { test } from "node:test";
import assert from "node:assert/strict";
import { cookie, hex, isPro, mergeStars, sha256Hex, stripeSignatureOk } from "./rules.js";

async function sign(payload, secret, t) {
  const enc = new TextEncoder();
  const key = await crypto.subtle.importKey("raw", enc.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return `t=${t},v1=${hex(new Uint8Array(await crypto.subtle.sign("HMAC", key, enc.encode(`${t}.${payload}`))))}`;
}

test("stripe signatures", async () => {
  const body = '{"type":"customer.subscription.updated"}';
  const header = await sign(body, "whsec_test", 1_700_000_000);
  assert.ok(await stripeSignatureOk(body, header, "whsec_test", 1_700_000_100));
  assert.ok(!(await stripeSignatureOk(body, header, "whsec_other", 1_700_000_100)), "wrong secret");
  assert.ok(!(await stripeSignatureOk("{}", header, "whsec_test", 1_700_000_100)), "tampered body");
  assert.ok(!(await stripeSignatureOk(body, header, "whsec_test", 1_700_001_000)), "too old");
  assert.ok(!(await stripeSignatureOk(body, "v1=abcd", "whsec_test", 1_700_000_000)), "no timestamp");
  assert.ok(await stripeSignatureOk(body, `${header},v1=00ff`, "whsec_test", 1_700_000_000), "any v1 may match");
  assert.ok(await stripeSignatureOk(body, `t=1700000000,v1=zz,${header.split(",")[1]}`, "whsec_test", 1_700_000_000), "bad hex is skipped");
});

test("stars merge to the best of both", () => {
  assert.equal(mergeStars("3,0,1", "1,2"), "3,2,1");
  assert.equal(mergeStars("", "2,1"), "2,1");
  assert.equal(mergeStars("9,x,2", "0"), "0,0,2");
});

test("cookies", () => {
  assert.equal(cookie("a=1; nex_session=abc; b=2", "nex_session"), "abc");
  assert.equal(cookie("nex_sessionx=1", "nex_session"), null);
});

test("pro statuses", () => {
  assert.ok(isPro("active") && isPro("past_due"));
  assert.ok(!isPro("canceled") && !isPro("incomplete") && !isPro(null));
});

test("session tokens are stored as SHA-256", async () => {
  assert.equal(await sha256Hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
});
