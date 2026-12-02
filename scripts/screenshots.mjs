#!/usr/bin/env node
// Screenshots pages at desktop and phone width with headless Chrome, driven over the Chrome
// DevTools Protocol with Node's built-in WebSocket: no Playwright, no Puppeteer, nothing to download.
//
//   node scripts/screenshots.mjs [options] PATH [NAME=PATH ...]
//
//   --base URL        site to capture (default https://koma.test; Herd's local certificate is accepted)
//   --out DIR         where the PNGs go (default ./screenshots, which git ignores)
//   --login EMAIL     log in first through the real /login form; the password comes from
//                     KOMA_PASSWORD (default "password", the seeded test accounts' password)
//   --dark            emulate a dark colour scheme
//   --only desktop    or phone: capture one width only
//
// Each page is saved as <out>/<name>-desktop.png (1440 wide) and <name>-phone.png (390 wide, 2x).
// Motion is captured as reduced, so nothing is caught halfway through an animation.

import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const CHROME = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const VIEWPORTS = [
    { name: 'desktop', width: 1440, height: 900, scale: 1, mobile: false },
    { name: 'phone', width: 390, height: 844, scale: 2, mobile: true },
];
const MAX_HEIGHT = 6000;

const options = { base: 'https://koma.test', out: 'screenshots', login: '', dark: false, only: null, pages: [] };
const args = process.argv.slice(2);
while (args.length) {
    const arg = args.shift();
    if (arg === '--base') options.base = args.shift().replace(/\/$/, '');
    else if (arg === '--out') options.out = args.shift();
    else if (arg === '--login') options.login = args.shift();
    else if (arg === '--dark') options.dark = true;
    else if (arg === '--only') options.only = args.shift();
    else if (arg.startsWith('--')) fail(`unknown option ${arg}`);
    else options.pages.push(arg);
}
if (!options.pages.length) fail('give at least one path, such as / or series=/series');

function fail(message) {
    console.error(`screenshots: ${message}`);
    process.exit(1);
}

function nameFor(page) {
    const split = page.indexOf('=');
    if (split > 0 && !page.startsWith('/')) return [page.slice(0, split), page.slice(split + 1)];
    const name =
        page
            .replace(/^\/+/, '')
            .replace(/[^a-z0-9]+/gi, '-')
            .replace(/^-|-$/g, '') || 'landing';
    return [name.toLowerCase(), page];
}

const profile = mkdtempSync(join(tmpdir(), 'koma-screenshots-'));
const chrome = spawn(
    CHROME,
    [
        '--headless=new',
        '--remote-debugging-port=0',
        `--user-data-dir=${profile}`,
        '--no-first-run',
        '--no-default-browser-check',
        '--hide-scrollbars',
        '--ignore-certificate-errors',
        '--mute-audio',
        'about:blank',
    ],
    { stdio: ['ignore', 'ignore', 'pipe'] },
);

try {
    await capture(await devtoolsUrl());
} catch (error) {
    console.error(`screenshots: ${error.message}`);
    process.exitCode = 1;
} finally {
    const exited = new Promise((done) => chrome.once('exit', done));
    chrome.kill();
    await Promise.race([exited, new Promise((later) => setTimeout(later, 5_000))]);
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}

function devtoolsUrl() {
    return new Promise((resolveUrl, reject) => {
        let output = '';
        chrome.stderr.on('data', (chunk) => {
            output += chunk;
            const match = output.match(/DevTools listening on (ws:\/\/\S+)/);
            if (match) resolveUrl(match[1]);
        });
        chrome.on('exit', (code) => reject(new Error(`Chrome exited with ${code} before it was ready`)));
        setTimeout(() => reject(new Error('Chrome did not start within 15 seconds')), 15_000);
    });
}

async function capture(url) {
    const socket = new WebSocket(url);
    await new Promise((ready, reject) => {
        socket.onopen = ready;
        socket.onerror = () => reject(new Error('could not connect to Chrome'));
    });

    let lastId = 0;
    const pending = new Map();
    const listeners = new Set();
    socket.onmessage = ({ data }) => {
        const message = JSON.parse(data);
        const waiting = pending.get(message.id);
        if (waiting) {
            pending.delete(message.id);
            if (message.error) waiting.reject(new Error(`${waiting.method}: ${message.error.message}`));
            else waiting.resolve(message.result);
        } else {
            for (const listener of listeners) listener(message);
        }
    };
    const send = (method, params = {}, sessionId) =>
        new Promise((done, reject) => {
            const id = ++lastId;
            pending.set(id, { resolve: done, reject, method });
            socket.send(JSON.stringify({ id, method, params, sessionId }));
        });

    const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    const page = (method, params) => send(method, params, sessionId);
    const next = (method) =>
        new Promise((done, reject) => {
            const timer = setTimeout(() => reject(new Error(`timed out waiting for ${method}`)), 30_000);
            const listener = (message) => {
                if (message.method === method && message.sessionId === sessionId) {
                    listeners.delete(listener);
                    clearTimeout(timer);
                    done(message.params);
                }
            };
            listeners.add(listener);
        });

    const evaluate = async (expression) => {
        const { result, exceptionDetails } = await page('Runtime.evaluate', {
            expression,
            awaitPromise: true,
            returnByValue: true,
        });
        if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
        return result.value;
    };
    const waitFor = async (condition, what) => {
        for (let tries = 0; tries < 100; tries++) {
            if (await evaluate(`Boolean(${condition})`)) return;
            await new Promise((later) => setTimeout(later, 100));
        }
        throw new Error(`timed out ${what}`);
    };
    // Inertia renders the page after its JavaScript loads, then fonts and images settle.
    const settle = async () => {
        await waitFor(
            `document.querySelector('#app')?.children.length`,
            `rendering ${await evaluate('location.href')}`,
        );
        await evaluate(
            `document.fonts.ready.then(() => Promise.all([...document.images].map((image) => image.complete || new Promise((done) => { image.onload = image.onerror = done; }))))`,
        );
        await new Promise((later) => setTimeout(later, 300));
    };
    const visit = async (target) => {
        const loaded = next('Page.loadEventFired');
        const { errorText } = await page('Page.navigate', { url: target });
        if (errorText) throw new Error(`${target}: ${errorText}`);
        await loaded;
        await settle();
    };

    await page('Page.enable');
    await page('Runtime.enable');
    // Herd adds its own "Edit with Herd" badge to local pages; it isn't part of the app.
    await page('Network.enable');
    await page('Network.setBlockedURLs', { urls: ['*/herd-studio/*'] });
    await page('Emulation.setEmulatedMedia', {
        features: [
            { name: 'prefers-reduced-motion', value: 'reduce' },
            { name: 'prefers-color-scheme', value: options.dark ? 'dark' : 'light' },
        ],
    });

    if (options.login) {
        await visit(`${options.base}/login`);
        // Fill the real form the way a person would, so the login runs every check it normally does.
        const fill = (name, value) =>
            evaluate(`(() => {
                const input = document.querySelector('input[name=${name}]');
                Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(input, ${JSON.stringify(value)});
                input.dispatchEvent(new Event('input', { bubbles: true }));
            })()`);
        await fill('email', options.login);
        await fill('password', process.env.KOMA_PASSWORD ?? 'password');
        await evaluate(`document.querySelector('input[name=password]').form.requestSubmit()`);
        try {
            await waitFor(`!location.pathname.startsWith('/login')`, 'logging in');
        } catch {
            const shown = await evaluate(
                `document.querySelector('main, form')?.innerText.replace(/\\s+/g, ' ').slice(0, 300)`,
            );
            throw new Error(`logging in as ${options.login} failed; the page says: ${shown}`);
        }
        await settle();
        console.log(`Logged in as ${options.login}, landed on ${await evaluate('location.pathname')}`);
    }

    const out = resolve(options.out);
    mkdirSync(out, { recursive: true });

    for (const viewport of VIEWPORTS.filter((viewport) => !options.only || viewport.name === options.only)) {
        await page('Emulation.setDeviceMetricsOverride', {
            width: viewport.width,
            height: viewport.height,
            deviceScaleFactor: viewport.scale,
            mobile: viewport.mobile,
        });
        await page('Emulation.setTouchEmulationEnabled', { enabled: viewport.mobile });

        for (const entry of options.pages) {
            const [name, path] = nameFor(entry);
            await visit(`${options.base}${path}`);
            // Grow the window to the whole page, so sticky sidebars and fixed bars land where
            // a reader expects them instead of stopping at the first screenful.
            const { cssContentSize } = await page('Page.getLayoutMetrics');
            const height = Math.min(Math.max(Math.ceil(cssContentSize.height), viewport.height), MAX_HEIGHT);
            await page('Emulation.setDeviceMetricsOverride', {
                width: viewport.width,
                height,
                deviceScaleFactor: viewport.scale,
                mobile: viewport.mobile,
            });
            await new Promise((later) => setTimeout(later, 250));
            const { data } = await page('Page.captureScreenshot', { format: 'png' });
            await page('Emulation.setDeviceMetricsOverride', {
                width: viewport.width,
                height: viewport.height,
                deviceScaleFactor: viewport.scale,
                mobile: viewport.mobile,
            });
            const file = join(out, `${name}-${viewport.name}.png`);
            writeFileSync(file, Buffer.from(data, 'base64'));
            console.log(file);
        }
    }

    socket.close();
}
