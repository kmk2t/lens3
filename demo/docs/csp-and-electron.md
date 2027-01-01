# CSP and Electron

What a page with a Content Security Policy has to allow, what an app with a protocol of its own has to do, and which licenses to ship.

## Content Security Policy

A page with a Content Security Policy has to allow WebAssembly, the workers, and the requests for the
`.wasm` files and the models:

```
script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
```

`'wasm-unsafe-eval'` does not allow `eval` of JavaScript. Without `worker-src`, the rule for scripts
counts. Add the servers of your models to `connect-src`, and `blob:` when you load from such a URL.

## Electron and other apps

An app with a protocol of its own, such as one made with Electron, also has to let `fetch` use it, and to
send `.wasm` files as `application/wasm`:

```js
protocol.registerSchemesAsPrivileged([
  { scheme: "app", privileges: { standard: true, secure: true, supportFetchAPI: true } },
]);
```

## Licenses to ship

The package has the licenses of the code of others in `NOTICE`. Ship it with your app, together with
`LICENSE`.
