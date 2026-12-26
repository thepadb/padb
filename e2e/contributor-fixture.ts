import type { Page } from '@playwright/test';
import { expect } from './browser-errors';
import { fixtureSql, setReviewFixture } from './seed';

export async function signInContributor(
    page: Page,
    role: 'contributor' | 'trusted_contributor' | 'moderator' | 'admin' = 'contributor',
) {
    const username = `Review-${crypto.randomUUID().slice(0, 8)}`;
    const email = `${username.toLowerCase()}@example.test`;
    const password = 'a different test password';
    fixtureSql(
        `INSERT INTO users (public_id, name, email, email_verified_at, username, password, terms_version,
                            terms_accepted_at, joined_at, created_at, updated_at)
         VALUES (:'public_id', '', :'email', now(), :'username', :'password_hash', '2026-12-01', now(), now(), now(), now());`,
        {
            public_id: crypto.randomUUID(),
            email,
            username,
            password_hash: '$2y$12$abcdefghijklmnopqrstuuHckPXH/4xKEGzqViUZGE/fbtrl3x2pG',
        },
    );
    await page.goto('/sign-in');
    const signIn = page.getByRole('form', { name: 'Sign in' });
    await signIn.getByLabel('Email address').fill(email);
    await signIn.getByLabel('Password', { exact: true }).fill(password);
    await signIn.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL('/');
    if (role !== 'contributor') setReviewFixture(username, role, true);
    return { username };
}
