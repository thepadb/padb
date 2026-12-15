# Pages render on the server, in a service of their own

Every page is rendered on the server first, with Inertia's server-side rendering, so it arrives as HTML, loads fast and works before JavaScript runs (for example the Park list's Country filter, a plain GET form until the page hydrates). A Node process runs the SSR bundle (`bootstrap/ssr/app.js`, built by `vp build --ssr`), and the app asks it for each page's first load; if it is down, the page still answers and renders in the browser. Titles and meta tags are set on the server with Laravel Rust's `head::merge`, not Inertia's `<Head>`. The title template and default meta tags are configured once, in `with_head`, since without them every title ends "· Laravel" ("Alton Towers · Laravel").

The app and SSR are one Docker image, run as two services in one Dokploy Compose service (`compose.deploy.yml`):

* **The image** holds the app's binary, the built assets (`public/`), the SSR bundle, the views (`resources/views/`), `storage/`, Node to run the bundle, and `ca-certificates`, without which the SSR client and SMTP over TLS fail. The bundle is built with `ssr: { noExternal: true }` in `vite.config.ts`, so it carries its npm packages and the image needs no `node_modules`.
* **The app service** migrates (ADR 0017), then serves.
* **The SSR service** runs `node bootstrap/ssr/app.js`. In Compose, `network_mode: "service:app"` gives it the app's network namespace, so upstream Laravel Rust reaches it at its default `http://127.0.0.1:13714`. Compose starts the app before SSR; until SSR is ready, the app falls back to rendering in the browser.
* Postgres has a healthcheck, and both services restart (`unless-stopped`), since the app can start before Postgres accepts connections.

We chose rendering on the server over rendering only in the browser because pages must work without JavaScript and appear without a flash of empty shell. Two containers can restart independently without a process supervisor. Sharing the network namespace avoids a framework fork and ties SSR to one app container; deploy an app and SSR pair together if adding an instance, and recreate the SSR container when replacing its app container.
