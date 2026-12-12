# Playwright

Playwrightを使ったローカル表示確認の記録。

## Zennの埋め込み図を公開前に測る

### 背景

Markdownから `html-embed` の断片を取り出し、Playwrightの `page.setContent()` で幅と高さを確認した。ダークモードはプレビューのHTMLルートに `data-theme="dark"` を付けて再現した。

### ハマりポイントと解決

macOSの実行サンドボックス内では、ヘッドレスChromeが `SIGABRT` で終了した。起動できる環境で、新しい一時プロファイルとChrome自身のサンドボックスを有効にした状態で測定した。幅320・340・700pxの各テーマで、図の高さは500px以内に収まり、横にはみ出さなかった。

### 掲載時の注意

この方法で確認するのはHTMLとCSSの描画。Zenn側で埋め込みが変換されたあとの表示は、Zennのプレビューで確認する。
