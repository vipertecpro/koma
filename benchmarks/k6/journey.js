// A visitor's journey through Koma, as k6 virtual users (VUs).
//
//   benchmarks/serve.sh                                  # terminal 1
//   k6 run benchmarks/k6/journey.js                      # terminal 2
//   k6 run -e VUS=100 -e HOLD=1m benchmarks/k6/journey.js
//
// oha hammers one URL as fast as it can. k6 instead runs a script per virtual user:
// each one loads the landing page, clicks through to the design page, fetches the
// meta API, and pauses between steps like a person reading. Each VU keeps its own
// cookies, so with SESSION_DRIVER=database it reuses one session instead of creating
// a row per request.
//
// The thresholds below are the pass/fail rules: k6 exits non-zero when one is broken.

import http from 'k6/http';
import { check, sleep } from 'k6';

const BASE_URL = __ENV.BASE_URL || 'http://127.0.0.1:8090';
const VUS = Number(__ENV.VUS || 50);
const HOLD = __ENV.HOLD || '30s';

export const options = {
    stages: [
        { duration: '10s', target: VUS }, // ramp up
        { duration: HOLD, target: VUS }, // hold
        { duration: '5s', target: 0 }, // ramp down
    ],
    thresholds: {
        http_req_failed: ['rate<0.01'],
        checks: ['rate>0.99'],
        'http_req_duration{step:landing}': ['p(95)<60'],
        'http_req_duration{step:design}': ['p(95)<60'],
        'http_req_duration{step:meta}': ['p(95)<25'],
    },
};

// Inertia embeds the page as JSON in <script data-page="app">. Its `version` is the
// asset version the client sends back on later visits.
function inertiaPage(response) {
    const json = response.html().find('script[data-page]').text();
    return json ? JSON.parse(json) : null;
}

export default function () {
    // 1. A first visit is a full page load: HTML with the page object inside.
    const landing = http.get(`${BASE_URL}/`, { tags: { step: 'landing' } });
    const page = inertiaPage(landing);
    check(landing, {
        'landing: status 200': (r) => r.status === 200,
        'landing: is an Inertia page': () => page !== null,
    });
    sleep(1);

    // 2. Clicking a link is an Inertia visit: the client asks for JSON, not HTML.
    const design = http.get(`${BASE_URL}/design`, {
        tags: { step: 'design' },
        headers: {
            'X-Inertia': 'true',
            'X-Inertia-Version': page ? String(page.version ?? '') : '',
            'X-Requested-With': 'XMLHttpRequest',
            Accept: 'text/html, application/xhtml+xml',
        },
    });
    check(design, {
        'design: status 200': (r) => r.status === 200,
        'design: is an Inertia JSON response': (r) => r.headers['X-Inertia'] === 'true',
    });
    sleep(1);

    // 3. The page's own API call.
    const meta = http.get(`${BASE_URL}/api/v1/meta`, { tags: { step: 'meta' } });
    check(meta, {
        'meta: status 200': (r) => r.status === 200,
        'meta: is JSON': (r) => (r.headers['Content-Type'] || '').includes('application/json'),
    });
    sleep(1);
}
