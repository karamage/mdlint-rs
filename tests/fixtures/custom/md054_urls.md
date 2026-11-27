# MD054 URL Edge Cases

<!-- markdownlint-configure-file {
  "MD013": false,
  "MD034": false,
  "MD051": false,
  "MD054": {
    "autolink": true,
    "inline": true,
    "full": false,
    "collapsed": false,
    "shortcut": false,
    "url_inline": false
  }
} -->

[https://example.com](https://example.com)
[http://example.com/path?a=1#b](http://example.com/path?a=1#b)
[mailto:user@example.com](mailto:user@example.com)
[custom+scheme:foo](custom+scheme:foo)
[file:///etc/hosts](file:///etc/hosts)
[http://[::1]:8080/](http://[::1]:8080/)
[http://example.com/with%20space](http://example.com/with%20space)
[http://example.com/with space](<http://example.com/with space>)
[relative/path.md](relative/path.md)
[foo:bar](foo:bar)
[https://日本語.jp/パス](https://日本語.jp/パス)
[http://127.0.0.1](http://127.0.0.1)
[http://256.256.256.256](http://256.256.256.256)
[http://user:pass@example.com](http://user:pass@example.com)
[javascript:void(0)](javascript:void(0))
[//protocol-relative.com](//protocol-relative.com)
[http://](http://)
[a:](a:)
[http://example.com/a(b)c](http://example.com/a\(b\)c)

[ref-valid]
[ref-bad-space]
[ref-relative]
[ref-scheme]

[ref-valid]: https://example.com/ref
[ref-bad-space]: <https://example.com/a b>
[ref-relative]: ./local.md
[ref-scheme]: custom:123
