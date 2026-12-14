import { STATUS_CODES } from 'node:http';
import {
    test as base,
    type BrowserContext,
    type ConsoleMessage,
    type Page,
    type Response,
    type WebError,
} from '@playwright/test';

export { expect } from '@playwright/test';

/** How a request fails: an HTTP status, or aborted before any response. */
type Failure = number | 'aborted';

export type BrowserErrors = {
    /** Expects one "Failed to load resource" console error for `url`; the test fails if it never comes. */
    allow: (url: string, failure: Failure) => void;
    /** Fails each request matching `url` with `failure`, expecting its console error. */
    failRoute: (
        page: Page,
        url: Parameters<Page['route']>[0],
        failure: Failure,
        options?: { times?: number },
    ) => ReturnType<Page['route']>;
};

type ResourceError = { url: string; text: string };
type Allowance = ResourceError & { required: boolean };

const resourceError = (failure: Failure) =>
    `Failed to load resource: ${
        failure === 'aborted'
            ? 'net::ERR_FAILED'
            : `the server responded with a status of ${failure} (${STATUS_CODES[failure]})`
    }`;

// Pages the app deliberately answers with an error status: the not found and Park removed pages.
const errorPageStatuses = [404, 410];

// Fails any test whose pages log a console error or throw, unless the test allowed that error.
export const test = base.extend<{ browserErrors: BrowserErrors }>({
    browserErrors: [
        async ({ baseURL, browser }, use) => {
            const pageErrors: Array<string> = [];
            const consoleErrors: Array<ResourceError> = [];
            const allowances: Array<Allowance> = [];
            const contexts = new Set<BrowserContext>();
            const expectError = (url: string, failure: Failure, required: boolean) => {
                allowances.push({ url: new URL(url, baseURL).href, text: resourceError(failure), required });
            };
            const allow = (url: string, failure: Failure) => expectError(url, failure, true);
            const onConsole = (message: ConsoleMessage) => {
                if (message.type() !== 'error') return;
                const { url } = message.location();
                consoleErrors.push({ url: url || message.page()?.url() || '', text: message.text() });
            };
            const onWebError = (webError: WebError) => {
                const error = webError.error();
                pageErrors.push(`pageerror at ${webError.page()?.url()}: ${error.stack ?? error.message}`);
            };
            const onResponse = (response: Response) => {
                const status = response.status();
                if (response.request().isNavigationRequest() && errorPageStatuses.includes(status)) {
                    expectError(response.url(), status, false);
                }
                const headers = response.headers();
                // Inertia uses 409 for fragment-preserving redirects and asset-version reloads.
                if (
                    status === 409
                    && (headers['x-inertia-redirect']
                        || (headers['x-inertia-location'] && headers['x-inertia-version']))
                ) {
                    expectError(response.url(), status, false);
                }
            };
            const watch = (context: BrowserContext) => {
                contexts.add(context);
                context.on('console', onConsole);
                context.on('weberror', onWebError);
                context.on('response', onResponse);
            };

            // Every context, not just the `page` fixture's, so specs' own guest contexts are watched too.
            browser.on('context', watch);
            for (const context of browser.contexts()) watch(context);
            try {
                await use({
                    allow,
                    failRoute: (page, url, failure, options) =>
                        page.route(
                            url,
                            route => {
                                allow(route.request().url(), failure);
                                return failure === 'aborted' ? route.abort() : route.fulfill({ status: failure });
                            },
                            options,
                        ),
                });
            } finally {
                browser.off('context', watch);
                for (const context of contexts) {
                    context.off('console', onConsole);
                    context.off('weberror', onWebError);
                    context.off('response', onResponse);
                }
            }
            const errors = [...pageErrors];
            for (const { url, text } of consoleErrors) {
                const matches = (allowance: Allowance) => allowance.url === url && allowance.text === text;
                // Use up required allowances first, so a leftover is always one that was optional.
                const required = allowances.findIndex(allowance => allowance.required && matches(allowance));
                const allowed = required >= 0 ? required : allowances.findIndex(matches);
                if (allowed >= 0) allowances.splice(allowed, 1);
                else errors.push(`console.error at ${url}: ${text}`);
            }
            for (const { url, text, required } of allowances) {
                if (required) errors.push(`allowed but never logged at ${url}: ${text}`);
            }
            if (errors.length) throw new Error(`Unexpected browser errors:\n${errors.join('\n')}`);
        },
        { auto: true },
    ],
});
