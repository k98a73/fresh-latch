import { compileDeclarativeMatchers, type DeepsecPlugin } from "deepsec/config";

const specs = [
  {
    "version": 1,
    "slug": "rs-laravel-route-get-products",
    "description": "公開カタログ GET /products の route 登録行を src/routes/catalog.rs から検出する。行頭が route.get で始まる公開側の行だけを対象にし、admin グループ内の連結形式 .get は rs-laravel-route-admin-products に任せる。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/routes/catalog.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*route\\.get\\(\"/products\"",
        "label": "公開 GET /products の route 登録"
      }
    ],
    "examples": [
      "route.get(\"/products\", products::index);"
    ],
    "closesSurfaceIds": [
      "public-catalog-read"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-route-customer-orders",
    "description": "顧客向け注文 API の route 登録 3 行（POST /orders、GET /orders/{order_id}、POST /orders/{order_id}/payment）を src/routes/catalog.rs から検出する。行頭の route 呼び出しに限定し、handler、モデル、照合ロジックは対象外。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/routes/catalog.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*route\\.post\\(\"/orders\"",
        "label": "POST /orders の route 登録"
      },
      {
        "source": "^\\s*route\\.get\\(\"/orders/\\{order_id\\}\"",
        "label": "GET /orders/{order_id} の route 登録"
      },
      {
        "source": "^\\s*route\\.post\\(\"/orders/\\{order_id\\}/payment\"",
        "label": "POST /orders/{order_id}/payment の route 登録"
      }
    ],
    "examples": [
      "route.post(\"/orders\", orders::store);",
      "route.get(\"/orders/{order_id}\", orders::show);",
      "route.post(\"/orders/{order_id}/payment\", payments::store);"
    ],
    "closesSurfaceIds": [
      "customer-order-flow"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-route-admin-products",
    "description": "admin グループ内の /products 登録を src/routes/catalog.rs から検出する。GET は行頭がドットで始まる連結形式、POST は route.post の行。公開 GET /products（route.get の行）とは行頭の形で区別する。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/routes/catalog.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*\\.get\\(\"/products\"",
        "label": "admin グループ内の GET /products の route 登録"
      },
      {
        "source": "^\\s*route\\.post\\(\"/products\"",
        "label": "admin グループ内の POST /products の route 登録"
      }
    ],
    "examples": [
      ".get(\"/products\", admin_products::index)",
      "route.post(\"/products\", admin_products::store);"
    ],
    "closesSurfaceIds": [
      "admin-product-management"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-route-admin-stock",
    "description": "admin グループ内の POST /admin/products/{product_id}/stock の route 登録行を src/routes/catalog.rs から検出する。在庫追加 API の registration primitive に限定し、handler は対象外。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/routes/catalog.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*route\\.post\\(\"/products/\\{product_id\\}/stock\"",
        "label": "admin POST /products/{product_id}/stock の route 登録"
      }
    ],
    "examples": [
      "route.post(\"/products/{product_id}/stock\", product_stock::store);"
    ],
    "closesSurfaceIds": [
      "admin-stock-addition"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-route-internal-expired-holds",
    "description": "Cloud Scheduler が呼ぶ internal グループ内の POST /internal/expired-holds/release の route 登録行（グループ prefix は /internal）を src/routes/catalog.rs から検出する。handler と scheduler key の検証は対象外。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/routes/catalog.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*route\\.post\\(\"/expired-holds/release\"",
        "label": "internal POST /expired-holds/release の route 登録"
      }
    ],
    "examples": [
      "route.post(\"/expired-holds/release\", expired_holds::store);"
    ],
    "closesSurfaceIds": [
      "cron-expired-holds-release"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-health-check",
    "description": "アプリ構成の health 登録（src/app.rs の .health 呼び出し、稼働確認パス /up）を検出する。health-and-version の registration primitive に限定する。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/app.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*\\.health\\(\"/up\"\\)",
        "label": "health 登録 /up"
      }
    ],
    "examples": [
      ".health(\"/up\");"
    ],
    "closesSurfaceIds": [
      "health-and-version"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-route-api-version",
    "description": "api グループ（prefix /api）内の GET /version 登録行（実パス /api/version）を src/routes/api.rs から検出する。laravel::VERSION を返す処理そのものは対象外。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/routes/api.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*route\\.get\\(\"/version\"",
        "label": "api グループ内の GET /version の route 登録"
      }
    ],
    "examples": [
      "route.get(\"/version\", async || Json(json!({ \"laravel\": laravel::VERSION })));"
    ],
    "closesSurfaceIds": [
      "health-and-version"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-console-command-release-expired-holds",
    "description": "console command 属性 orders:release-expired-holds の登録行（src/console/orders.rs の #[command]）を検出する。CLI の registration primitive に限定し、release 処理の本体は対象外。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/console/orders.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*#\\[command\\(\"orders:release-expired-holds\"\\)\\]",
        "label": "orders:release-expired-holds の command 属性"
      }
    ],
    "examples": [
      "#[command(\"orders:release-expired-holds\")]"
    ],
    "closesSurfaceIds": [
      "cli-orders-release-expired-holds"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-handler-products-index",
    "description": "GET /products（公開カタログ）の登録先ハンドラ products::index の定義。登録行は既存の rs-laravel-route-get-products が担当し、本 matcher はハンドラ本体を被覆する。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/handlers/products.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^pub async fn index\\(\\) -> laravel::Result<Json<Vec<ListedProduct>>>",
        "flags": "m",
        "label": "公開一覧ハンドラの定義"
      }
    ],
    "examples": [
      "pub async fn index() -> laravel::Result<Json<Vec<ListedProduct>>> {"
    ],
    "closesSurfaceIds": [
      "public-catalog-read"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-cors-public-config",
    "description": "公開 API の CORS 設定セクション cors() の定義。paths は api/* に限られており、GET /products に適用されるかは要確認。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/config/cors.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*fn cors\\(\\) -> Cors \\{",
        "flags": "m",
        "label": "CORS 設定セクションの登録"
      }
    ],
    "examples": [
      "fn cors() -> Cors {"
    ],
    "closesSurfaceIds": [
      "public-catalog-read"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-handler-orders-input",
    "description": "顧客向け注文ハンドラ（POST /orders、GET /orders/{order_id}）の入力抽出子。Valid<NewOrder> による本文検証と Query<OrderLookup> による照会条件。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/handlers/orders.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "Valid\\(input\\): Valid<NewOrder>",
        "label": "注文作成の入力抽出子"
      },
      {
        "source": "Query\\(lookup\\): Query<OrderLookup>",
        "label": "注文照会のクエリ抽出子"
      }
    ],
    "examples": [
      "pub async fn store(Valid(input): Valid<NewOrder>) -> laravel::Result<Created<StoredOrder>> {",
      "Query(lookup): Query<OrderLookup>,"
    ],
    "closesSurfaceIds": [
      "customer-order-flow"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-handler-payments-input",
    "description": "顧客向け決済ハンドラ（POST /orders/{order_id}/payment）の入力抽出子 Valid<NewPayment>。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/handlers/payments.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "Valid\\(input\\): Valid<NewPayment>",
        "label": "決済記録の入力抽出子"
      }
    ],
    "examples": [
      "Valid(input): Valid<NewPayment>,"
    ],
    "closesSurfaceIds": [
      "customer-order-flow"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-handler-admin-product-index-store",
    "description": "管理者の商品一覧（GET /admin/products）と商品登録（POST /admin/products）のハンドラ定義。同名の公開 index は rs-laravel-handler-products-index が担当する。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/handlers/admin_products.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^pub async fn index\\(\\) -> laravel::Result<Json<Vec<Product>>>",
        "flags": "m",
        "label": "管理者の商品一覧ハンドラ"
      },
      {
        "source": "Valid\\(input\\): Valid<NewProduct>",
        "label": "管理者の商品登録の入力抽出子"
      }
    ],
    "examples": [
      "pub async fn index() -> laravel::Result<Json<Vec<Product>>> {",
      "pub async fn store(Valid(input): Valid<NewProduct>) -> laravel::Result<Created<Product>> {"
    ],
    "closesSurfaceIds": [
      "admin-product-management"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-handler-product-stock-input",
    "description": "管理者の在庫追加（POST /admin/products/{product_id}/stock）のハンドラ入力。Params<i64> と Valid<StockAddition>。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/handlers/product_stock.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "Valid\\(input\\): Valid<StockAddition>",
        "label": "在庫追加の入力抽出子"
      }
    ],
    "examples": [
      "pub async fn store(Params(product_id): Params<i64>, Valid(input): Valid<StockAddition>) -> laravel::Result<NoContent> {"
    ],
    "closesSurfaceIds": [
      "admin-stock-addition"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-middleware-admin-key",
    "description": "X-Admin-API-Key を検証する require_admin_key と鍵比較 key_matches の定義。/admin 配下の管理系 surface の認可境界。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/middleware.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^pub async fn require_admin_key\\(",
        "flags": "m",
        "label": "管理者鍵のミドルウェア定義"
      },
      {
        "source": "^fn key_matches\\(",
        "flags": "m",
        "label": "鍵比較関数の定義"
      }
    ],
    "examples": [
      "pub async fn require_admin_key(admin: Section<Admin>, request: Request, next: Next) -> laravel::Result<Response> {",
      "fn key_matches(expected: &Option<String>, provided: Option<&str>) -> bool {"
    ],
    "closesSurfaceIds": [
      "admin-product-management",
      "admin-stock-addition"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-middleware-scheduler-key",
    "description": "X-Scheduler-Key を検証する require_scheduler_key と鍵比較 key_matches の定義。/internal 配下の期限切れ解放の認可境界。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/middleware.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^pub async fn require_scheduler_key\\(",
        "flags": "m",
        "label": "スケジューラ鍵のミドルウェア定義"
      },
      {
        "source": "^fn key_matches\\(",
        "flags": "m",
        "label": "鍵比較関数の定義"
      }
    ],
    "examples": [
      "pub async fn require_scheduler_key(",
      "fn key_matches(expected: &Option<String>, provided: Option<&str>) -> bool {"
    ],
    "closesSurfaceIds": [
      "cron-expired-holds-release"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-handler-expired-holds-store",
    "description": "内部の期限切れ解放（POST /internal/expired-holds/release）の登録先ハンドラ store の定義。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/handlers/expired_holds.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^pub async fn store\\(\\) -> laravel::Result<Json<ReleasedHolds>>",
        "flags": "m",
        "label": "内部解放ハンドラの定義"
      }
    ],
    "examples": [
      "pub async fn store() -> laravel::Result<Json<ReleasedHolds>> {"
    ],
    "closesSurfaceIds": [
      "cron-expired-holds-release"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-action-expired-holds-release",
    "description": "orders:release-expired-holds コマンドが実行する解放処理の本体 release()。#[command] の登録は既存の rs-laravel-console-command-release-expired-holds が担当する。cron からも呼ばれるが、cron は登録側（handler）の matcher で閉じる。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/actions/expired_holds.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^pub async fn release\\(\\) -> laravel::Result<ExpiredHoldRelease>",
        "flags": "m",
        "label": "期限切れ確保の解放処理の本体"
      }
    ],
    "examples": [
      "pub async fn release() -> laravel::Result<ExpiredHoldRelease> {"
    ],
    "closesSurfaceIds": [
      "cli-orders-release-expired-holds"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-section-admin-key-env",
    "description": "管理者 API 鍵の設定セクション（Section<Admin>、環境変数名 ADMIN_API_KEY）の登録。require_admin_key が参照する鍵の供給元。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/config/services.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "#\\[env\\(\"ADMIN_API_KEY\"\\)\\]",
        "label": "管理者鍵の環境変数バインディング"
      }
    ],
    "examples": [
      "#[env(\"ADMIN_API_KEY\")]"
    ],
    "closesSurfaceIds": [
      "admin-product-management",
      "admin-stock-addition"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-section-scheduler-key-env",
    "description": "スケジューラ鍵の設定セクション（Section<Scheduler>、環境変数名 SCHEDULER_KEY）の登録。require_scheduler_key が参照する鍵の供給元。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/config/services.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "#\\[env\\(\"SCHEDULER_KEY\"\\)\\]",
        "label": "スケジューラ鍵の環境変数バインディング"
      }
    ],
    "examples": [
      "#[env(\"SCHEDULER_KEY\")]"
    ],
    "closesSurfaceIds": [
      "cron-expired-holds-release"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-console-orders-module-load",
    "description": "src/console/mod.rs の `mod orders;`（CLI コマンド群の読み込み）を検出する。laravel-rust はコンパイル対象のモジュール内にある #[command] しか発見しないため、この宣言が orders:release-expired-holds の登録経路になる。#[command] 行は rs-laravel-console-command-release-expired-holds が担当する。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/console/mod.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*(?:pub )?mod orders;",
        "label": "CLI コマンド群 orders の読み込み宣言"
      }
    ],
    "examples": [
      "mod orders;"
    ],
    "closesSurfaceIds": [
      "cli-orders-release-expired-holds"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-mailable-order-confirmed",
    "description": "注文確定メールの Mailable 実装（impl Mailable for OrderConfirmed）を src/mail.rs から検出する。送信元は payments.rs の決済処理だけで、customer-order-flow の確定通知を担う framework primitive に限定する。送信呼び出し（mail::to(...).send(...)）は本 matcher の対象外。",
    "noiseTier": "normal",
    "filePatterns": [
      "src/mail.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^impl Mailable for OrderConfirmed\\s*\\{",
        "label": "注文確定メールの Mailable 実装"
      }
    ],
    "examples": [
      "impl Mailable for OrderConfirmed {"
    ],
    "closesSurfaceIds": [
      "customer-order-flow"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-public-input-declarations",
    "description": "顧客向け注文の入力宣言を、注文ハンドラ（orders.rs）と決済ハンドラ（payments.rs）に限定して検出する。#[validate(anyone)] は認証なしで送信できる入力型（NewOrder、NewPayment）の宣言、#[laravel::query] は照会条件 OrderLookup（email）の宣言。管理系の anyone（NewProduct、StockAddition）は filePatterns の対象外。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/http/handlers/orders.rs",
      "src/http/handlers/payments.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^\\s*#\\[validate\\(anyone\\)\\]",
        "label": "認証なしで送信できる入力型の宣言"
      },
      {
        "source": "^\\s*#\\[laravel::query\\]",
        "label": "照会条件の query 抽出子の宣言"
      }
    ],
    "examples": [
      "#[validate(anyone)]",
      "#[laravel::query]"
    ],
    "closesSurfaceIds": [
      "customer-order-flow"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-model-declarations",
    "description": "モデル定義の #[model] 属性行を src/models 配下から検出する。public-catalog-read と cli-orders-release-expired-holds の surface glob に含まれるモデル本体（product.rs、order.rs、order_item.rs）を被覆する。構造体本体は対象外。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/**/*.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^#\\[model\\]",
        "flags": "m",
        "label": "モデル定義の #[model] 属性"
      }
    ],
    "examples": [
      "#[model]"
    ],
    "closesSurfaceIds": [
      "public-catalog-read",
      "cli-orders-release-expired-holds"
    ]
  },
  {
    "version": 1,
    "slug": "rs-laravel-models-reexports",
    "description": "src/models/mod.rs のモデル再エクスポート（pub use）行を検出する。モデルモジュールの入口ファイルを、public-catalog-read と cli-orders-release-expired-holds の surface 被覆に含めるため。",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/mod.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "^pub use ",
        "flags": "m",
        "label": "モデルの再エクスポート"
      }
    ],
    "examples": [
      "pub use product::Product;"
    ],
    "closesSurfaceIds": [
      "public-catalog-read",
      "cli-orders-release-expired-holds"
    ]
  }
];

export const generatedMatchersPlugin: DeepsecPlugin = {
  name: "deepsec-generated-matchers",
  matchers: compileDeclarativeMatchers(specs),
};
