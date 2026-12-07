// PROTOTYPE: passkey registration, then sign-in through autofill, with Chrome's virtual authenticator.
import { chromium } from "playwright";

const base = "http://localhost:8000";
const userId = process.argv[2];
const browser = await chromium.launch();
const context = await browser.newContext();
const page = await context.newPage();
const cdp = await context.newCDPSession(page);
await cdp.send("WebAuthn.enable");
await cdp.send("WebAuthn.addVirtualAuthenticator", {
  options: { protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
});
const log = (...a) => console.log(...a);
page.on("console", (m) => m.type() === "error" && log("console:", m.text()));

const requests = [];
page.on("response", (r) => r.url().includes("passkeys") && requests.push(`${r.request().method()} ${new URL(r.url()).pathname} ${r.status()}`));
await page.goto(`${base}/spike-login/${userId}`);
log("signed in as:", await page.textContent("#who"));
await page.click("#register");
await page.waitForFunction(() => document.body.dataset.registered === "yes" || document.querySelector("#error")?.textContent, null, { timeout: 15000 });
log("registered:", await page.evaluate(() => document.body.dataset.registered ?? "no"), "error:", await page.textContent("#error"));

await page.goto(`${base}/spike-logout`);
log("after logout:", await page.textContent("#who"));

// Autofill: focus the username field; with one passkey and presence simulated, Chrome completes the conditional request.
await page.focus("#username");
await page.waitForURL((u) => !u.pathname.startsWith("/passkeys-demo"), { timeout: 15000 }).catch(() => log("stayed on the demo page"));
log("now at:", page.url());
await page.goto(`${base}/me`);
log("autofill, no click; /me says:", await page.textContent("body"));
log("responses:", requests.join(" | "));
await browser.close();
