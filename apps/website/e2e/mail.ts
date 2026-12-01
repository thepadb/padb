import { expect } from './test';
import { mailpitUrl } from './servers';

/** An email address no other test uses. */
export function newEmail(): string {
    return `someone-${crypto.randomUUID().slice(0, 8)}@example.com`;
}

/** The IDs of the emails Mailpit caught for `to`, newest first. */
async function emailIdsTo(to: string): Promise<Array<string>> {
    const search = await fetch(`${mailpitUrl}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`);
    return ((await search.json()) as { messages: Array<{ ID: string }> }).messages.map(message => message.ID);
}

/** The first link in the latest email Mailpit caught for `to`, waiting for it to arrive. */
export async function linkEmailedTo(to: string): Promise<string> {
    let text = '';
    await expect
        .poll(
            async () => {
                const [latest] = await emailIdsTo(to);
                if (!latest) return false;
                const message = await fetch(`${mailpitUrl}/api/v1/message/${latest}`);
                text = ((await message.json()) as { Text: string }).Text;
                return true;
            },
            { message: `an email to ${to}`, timeout: 10_000 },
        )
        .toBe(true);
    const link = /https?:\/\/\S+/.exec(text)?.[0];
    if (!link) throw new Error(`The email to ${to} has no link:\n${text}`);
    return link;
}

/** How many emails Mailpit caught for `to`. */
export async function emailsTo(to: string): Promise<number> {
    return (await emailIdsTo(to)).length;
}
