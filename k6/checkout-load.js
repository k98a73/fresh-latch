// K98-55: 商品一覧 → 注文作成 → 決済 を再現する k6 シナリオ。
// 実行手順は k6/README.md を参照する。
//
// 主な環境変数:
//   BASE_URL                 必須。例: https://<service>.run.app（末尾の / なし）
//   SCENARIO                 mixed（既定）| single（PRODUCT_IDS の先頭1商品を数量1で注文）
//                            | multi（PRODUCT_IDS の全商品を数量1ずつ1注文にまとめる）
//   PRODUCT_IDS              対象商品ID のカンマ区切り。省略時は販売中の全商品
//   STAGE_VUS                同時購入者数。段階ごとに 1000 / 2500 / 5000 で実行する（既定 1000）
//   RAMP / HOLD              立ち上げ時間と保持時間（既定 1m / 3m）
//   PAYMENT_FAILURE_RATE     決済失敗（failure）にする割合（既定 0.1）
//   ABANDON_RATE             注文後に決済しない購入者の割合（既定 0.1）
//   THINK_TIME_S             注文から決済までの待ち秒数（既定 1）
//
// 409（在庫不足）は想定内として別カウンタに集計する。5xx・タイムアウト・想定外のステータスは
// unexpected_errors に集計する。429（レート制限）は想定内として rate_limited に、
// 決済の 403（モック決済が無効）は想定内として payment_disabled に集計し、unexpected_errors には入れない。
// 在庫の不変条件は k6 では確認せず、k6/verify-invariant.sql で確認する。

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Counter, Rate } from 'k6/metrics';

const BASE_URL = __ENV.BASE_URL;
const SCENARIO = __ENV.SCENARIO || 'mixed';
const STAGE_VUS = Number(__ENV.STAGE_VUS || 1000);
const RAMP = __ENV.RAMP || '1m';
const HOLD = __ENV.HOLD || '3m';
const PAYMENT_FAILURE_RATE = Number(__ENV.PAYMENT_FAILURE_RATE || 0.1);
const ABANDON_RATE = Number(__ENV.ABANDON_RATE || 0.1);
const THINK_TIME_S = Number(__ENV.THINK_TIME_S || 1);
const PRODUCT_IDS = (__ENV.PRODUCT_IDS || '')
  .split(',')
  .map((id) => id.trim())
  .filter((id) => id.length > 0)
  .map(Number);

if (!BASE_URL) {
  throw new Error('BASE_URL is required');
}
if (!['mixed', 'single', 'multi'].includes(SCENARIO)) {
  throw new Error(`Unknown SCENARIO: ${SCENARIO}`);
}
if (SCENARIO === 'single' && PRODUCT_IDS.length < 1) {
  throw new Error('SCENARIO=single requires PRODUCT_IDS');
}
if (SCENARIO === 'multi' && PRODUCT_IDS.length < 2) {
  throw new Error('SCENARIO=multi requires at least two PRODUCT_IDS');
}

const JSON_HEADERS = { 'Content-Type': 'application/json', Accept: 'application/json' };
// 想定内のステータスは http_req_failed に数えない。
const expectStatuses = (...codes) => http.expectedStatuses(...codes);

const ordersCreated = new Counter('orders_created');
const insufficientStock = new Counter('orders_insufficient_stock');
const abandoned = new Counter('orders_abandoned');
const paymentsSucceeded = new Counter('payments_success');
const paymentsFailed = new Counter('payments_failure');
const unexpectedErrors = new Rate('unexpected_errors');
const unexpectedErrorCount = new Counter('unexpected_error_count');
const serverErrors = new Counter('http_5xx_errors');
const timeouts = new Counter('http_timeouts');
// 想定内だが件数を見たい応答。しきい値は付けない（割合は rate_limited / http_reqs で読む）。
const rateLimited = new Counter('rate_limited');
const paymentDisabled = new Counter('payment_disabled');

export const options = {
  scenarios: {
    checkout: {
      executor: 'ramping-vus',
      startVUs: 0,
      stages: [
        { duration: RAMP, target: STAGE_VUS },
        { duration: HOLD, target: STAGE_VUS },
        { duration: '30s', target: 0 },
      ],
      gracefulStop: '30s',
    },
  },
  // しきい値は暫定。違反しても実行は止めず、レポートで打ち止めを判断する。
  thresholds: {
    unexpected_errors: ['rate<0.01'],
    'http_req_duration{name:create_order}': ['p(95)<1000'],
    'http_req_duration{name:payment}': ['p(95)<1000'],
  },
};

// 想定内のステータスか判定し、想定外なら unexpected_errors に記録する。
// 429 は想定内（レート制限）として rate_limited に数える。403 は expectedStatuses に含まれる
// 呼び出し（決済）でだけ想定内（モック決済の無効化）として payment_disabled に数える。
// タイムアウト（status 0）と 5xx は別のカウンタにも集計する。
// 返り値が true のときだけ、呼び出し側は 201 / 200 の成功として続きを処理する。
function expect(res, expectedStatuses) {
  if (res.status === 429) {
    rateLimited.add(1);
    unexpectedErrors.add(false);
    return false;
  }
  if (res.status === 403 && expectedStatuses.includes(403)) {
    paymentDisabled.add(1);
    unexpectedErrors.add(false);
    return false;
  }
  const ok = expectedStatuses.includes(res.status);
  unexpectedErrors.add(!ok);
  if (!ok) {
    unexpectedErrorCount.add(1);
    if (res.status === 0) {
      timeouts.add(1);
    } else if (res.status >= 500) {
      serverErrors.add(1);
    }
  }
  return ok;
}

// 販売中の商品を取得する。在庫が 0 の商品も含める（売り切れ後の 409 を測定するため）。
function listProducts() {
  const res = http.get(`${BASE_URL}/products`, {
    headers: JSON_HEADERS,
    tags: { name: 'list_products' },
    responseCallback: expectStatuses(200, 429),
  });
  if (!expect(res, [200])) {
    return [];
  }
  return res.json().filter((p) => PRODUCT_IDS.length === 0 || PRODUCT_IDS.includes(p.id));
}

function randomInt(min, max) {
  return min + Math.floor(Math.random() * (max - min + 1));
}

// 注文明細を組み立てる。在庫が足りない注文も送り、409 として集計する。
function buildItems(products) {
  if (SCENARIO === 'single') {
    const target = products.find((p) => p.id === PRODUCT_IDS[0]);
    return target ? [{ product_id: target.id, quantity: 1 }] : [];
  }
  if (SCENARIO === 'multi') {
    // 全商品を1注文にまとめる。どれか1つでも不足なら注文全体が 409 になる。
    return PRODUCT_IDS.map((id) => ({ product_id: id, quantity: 1 }));
  }
  if (products.length === 0) {
    return [];
  }
  const target = products[randomInt(0, products.length - 1)];
  return [{ product_id: target.id, quantity: randomInt(1, target.per_order_limit) }];
}

export default function () {
  const products = SCENARIO === 'multi' ? [] : listProducts();
  if (SCENARIO !== 'multi' && products.length === 0) {
    sleep(1);
    return;
  }

  const items = buildItems(products);
  if (items.length === 0) {
    sleep(1);
    return;
  }

  const email = `buyer.vu${__VU}.it${__ITER}.${Math.random().toString(36).slice(2, 8)}@example.com`;
  const order = http.post(`${BASE_URL}/orders`, JSON.stringify({ email, items }), {
    headers: JSON_HEADERS,
    tags: { name: 'create_order' },
    responseCallback: expectStatuses(201, 409, 429),
  });

  if (order.status === 409) {
    insufficientStock.add(1);
    unexpectedErrors.add(false);
    sleep(THINK_TIME_S || 1);
    return;
  }
  if (!expect(order, [201])) {
    sleep(1);
    return;
  }
  ordersCreated.add(1);
  const body = order.json();
  check(body, { 'order is pending': (o) => o.status === 'pending' });

  if (Math.random() < ABANDON_RATE) {
    abandoned.add(1);
    return;
  }

  sleep(THINK_TIME_S);

  const outcome = Math.random() < PAYMENT_FAILURE_RATE ? 'failure' : 'success';
  const payment = http.post(`${BASE_URL}/orders/${body.id}/payment`, JSON.stringify({ email, outcome }), {
    headers: JSON_HEADERS,
    tags: { name: 'payment' },
    responseCallback: expectStatuses(200, 403, 429),
  });
  if (!expect(payment, [200, 403])) {
    sleep(1);
    return;
  }
  if (outcome === 'success') {
    paymentsSucceeded.add(1);
  } else {
    paymentsFailed.add(1);
  }
}
