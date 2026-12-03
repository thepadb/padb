// Signing up, verifying and onboarding through the pages, as a person does, for any spec that needs an account. See ADR 0013
import type { Page } from '@playwright/test';
import { linkEmailedTo } from './mail';
import { admin } from './seed';
import { expect } from './test';

export const password = 'correct horse battery';

/** A client address no other test uses, as the deployed proxy sets it. */
export function newClientAddress(): string {
    const octet = () => Math.floor(Math.random() * 254) + 1;
    return `10.${octet()}.${octet()}.${octet()}`;
}

export const header = (page: Page) => page.getByRole('banner');

/** The header's account menu, named for who is signed in. */
export const accountMenuButton = (page: Page) => header(page).getByRole('button', { name: /^Signed in as / });

/** Opens the header's account menu, once hydrated, returning it once it has finished scaling in. */
export async function openAccountMenu(page: Page) {
    await accountMenuButton(page).click();
    const menu = page.getByRole('menu');
    await expect(menu).toBeVisible();
    await menu.evaluate(element => Promise.all(element.getAnimations().map(animation => animation.finished)));
    return menu;
}

/** Signs out from the account menu, ending signed out. */
export async function signOut(page: Page) {
    await (await openAccountMenu(page)).getByRole('menuitem', { name: 'Sign out' }).click();
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
}

export async function signUp(page: Page, email: string) {
    await page.goto('/sign-up');
    const form = page.getByRole('form', { name: 'Sign up' });
    await form.getByLabel('Email').fill(email);
    await form.getByLabel('Password').fill(password);
    await form.getByRole('button', { name: 'Sign up' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Check your email' })).toBeVisible();
}

export async function signIn(page: Page, email: string, withPassword = password) {
    await page.goto('/sign-in');
    const form = page.getByRole('form', { name: 'Sign in' });
    await form.getByLabel('Email').fill(email);
    await form.getByLabel('Password').fill(withPassword);
    await form.getByRole('button', { name: 'Sign in' }).click();
}

/** A username no other test uses. */
export function newUsername(): string {
    return `someone_${crypto.randomUUID().slice(0, 8)}`;
}

/** Fills in the welcome page and sends it. */
export async function chooseUsername(page: Page, username: string, acceptTerms = true) {
    const form = page.getByRole('form', { name: 'Welcome' });
    const start = form.getByRole('button', { name: 'Start editing' });
    // Shown once hydrated, before which the checkbox can't be ticked
    await expect(start).toBeVisible();
    await form.getByLabel('Username').fill(username);
    if (acceptTerms) await form.getByRole('checkbox', { name: 'I accept the contributor terms' }).check();
    await start.click();
}

/** Signs up as `email`, follows the emailed link and onboards as `username`, ending on the home page. */
export async function onboard(page: Page, email: string, username = newUsername()) {
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    await chooseUsername(page, username);
    await expect(page).toHaveURL('/');
}

/**
 * Onboards as `email` and passes review, as a Moderator's promotion does, so their saves go live rather than await
 * review. See ADR 0013
 */
export async function onboardPastReview(page: Page, email: string, username = newUsername()) {
    await onboard(page, email, username);
    await admin(['promote', username]);
}

/** Onboards as `email`, then signs out, ending signed out with an account to sign in to and one email sent. */
export async function haveAccount(page: Page, email: string) {
    await onboard(page, email);
    await signOut(page);
}
