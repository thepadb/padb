import { randomBytes } from 'node:crypto';
import { type APIRequestContext, expect, type Page } from '@playwright/test';

const mailpit = `http://127.0.0.1:${process.env.MAILPIT_PORT ?? '8025'}`;
export const password = 'a long test password';

export async function emailLink(request: APIRequestContext, email: string, subject: string) {
    let link: string | undefined;
    await expect
        .poll(async () => {
            const search = await request.get(`${mailpit}/api/v1/search`, { params: { query: `to:${email}` } });
            const { messages } = (await search.json()) as { messages: Array<{ ID: string; Subject: string }> };
            const message = messages.find(message => message.Subject === subject);
            if (message) {
                const response = await request.get(`${mailpit}/api/v1/message/${message.ID}`);
                const { Text } = (await response.json()) as { Text: string };
                link = Text.split(/\r?\n/).find(line => line.startsWith('http'));
            }
            return link;
        })
        .toBeTruthy();
    if (!link) throw new Error('Expected an account link');
    return link;
}

export async function setUniqueClientIp(page: Page) {
    const client = randomBytes(8).toString('hex').match(/.{4}/g)?.join(':');
    await page.setExtraHTTPHeaders({ 'X-Forwarded-For': `2001:db8::${client}` });
}

export async function register(page: Page, email: string) {
    await setUniqueClientIp(page);
    await page.goto('/sign-up');
    await page.getByLabel('Email address').fill(email);
    await page.getByRole('button', { name: 'Sign up' }).click();
    await expect(page.getByRole('heading', { name: 'Check your email' })).toBeVisible();
    return emailLink(page.request, email, 'Verify your email for PADB');
}

export async function verifyEmail(page: Page, link: string) {
    await page.goto(link);
    await expect(page.getByRole('heading', { name: 'Welcome to PADB' })).toBeVisible();
}
