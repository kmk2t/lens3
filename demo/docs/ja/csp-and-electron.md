# CSP と Electron

Content Security Policy のあるページで許すもの、独自のプロトコルのアプリでやること、一緒に配るライセンス。

## Content Security Policy

Content Security Policy のあるページでは、WebAssembly、Worker、`.wasm` とモデルの読み込みを許します。

```
script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
```

`'wasm-unsafe-eval'` は、JavaScript の `eval` を許しません。`worker-src` が無ければ、スクリプトの決まりが使われます。モデルを別のサーバーから読むならそのサーバーを、`blob:` の URL から読むなら `blob:` を、`connect-src` に足します。

## Electron などのアプリ

Electron のアプリなど、独自のプロトコルを使うときは、`fetch` で使えるようにし、`.wasm` を `application/wasm` で返します。

```js
protocol.registerSchemesAsPrivileged([
  { scheme: "app", privileges: { standard: true, secure: true, supportFetchAPI: true } },
]);
```

## 一緒に配るライセンス

パッケージの `NOTICE` には、ほかの人のコードのライセンスが入っています。アプリを配るときに、`LICENSE` と一緒に入れてください。
