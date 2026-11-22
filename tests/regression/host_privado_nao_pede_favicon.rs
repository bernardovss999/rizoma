// Host privado, loopback e Tailscale não viram pedido de favicon.
use crate::contratos::classificacao_host::is_public_favicon_host;
use crate::contratos::favicon::{favicon_url_for_origin, tool_activity_favicon_url, ActivityIcon};

#[test]
fn publico_e_privado() {
    for host in ["github.com", "www.google.com", "t3.chat", "sub.domain.example.co.uk", "8.8.8.8", "1.1.1.1", "100.200.1.1", "172.32.0.1", "192.167.1.1", "11.0.0.1", "100.63.255.255", "100.128.0.1", "2606:4700:4700::1111", "::ffff:8.8.8.8", "::ffff:808:808", "github.com.", "10.0.0.999", "10.0.0"] {
        assert!(is_public_favicon_host(host), "{host}");
    }
    for host in ["0.0.0.0", "10.0.0.1", "10.255.255.255", "127.0.0.1", "192.168.1.10", "172.16.0.1", "172.31.255.255", "169.254.1.1", "100.64.0.1", "100.100.100.100", "100.126.17.15", "100.127.255.255", "localhost", "air", "printer.local", "localhost.localdomain", "api.internal", "router.home.arpa", "home.arpa", "box.tailnet.ts.net", "AIR.TAILE8BEA7.TS.NET", "::1", "[::1]", "fd00::1", "fc00::1", "fe80::1", "FD12:3456::1", "::ffff:192.168.1.10", "::ffff:10.0.0.1", "::ffff:100.126.17.15", "[::ffff:192.168.1.10]", "::ffff:c0a8:010a", "::ffff:a00:1", "localhost.", "printer.local.", "api.internal.", "box.tailnet.ts.net.", "air.", "app.localhost", "api.app.localhost", "APP.LOCALHOST", "", "   "] {
        assert!(!is_public_favicon_host(host), "{host}");
    }
}

#[test]
fn favicon_so_do_host_publico_e_da_origem_da_pagina() {
    assert_eq!(favicon_url_for_origin(Some("https://github.com:8443/pingdotgg/t3code?private=query"), 64).as_deref(), Some("https://www.google.com/s2/favicons?domain=github.com&sz=64"));
    assert_eq!(favicon_url_for_origin(None, 32), None);
    assert_eq!(favicon_url_for_origin(Some("invalid URL"), 32), None);
    assert_eq!(favicon_url_for_origin(Some("file:///tmp/private"), 32), None);
    assert_eq!(tool_activity_favicon_url(ActivityIcon { page_url: "https://example.com/docs/page?q=1", favicon_url: None, favicon_url_dark: None }, "light").as_deref(), Some("https://example.com/favicon.ico"));
    assert_eq!(tool_activity_favicon_url(ActivityIcon { page_url: "http://localhost:5173/app", favicon_url: None, favicon_url_dark: None }, "light").as_deref(), Some("http://localhost:5173/favicon.ico"));
    assert_eq!(tool_activity_favicon_url(ActivityIcon { page_url: "https://example.com/docs", favicon_url: Some("https://example.com/icon.png"), favicon_url_dark: None }, "light").as_deref(), Some("https://example.com/icon.png"));
    assert_eq!(tool_activity_favicon_url(ActivityIcon { page_url: "https://example.com/docs", favicon_url: Some("chrome-extension://example/_favicon/"), favicon_url_dark: None }, "light").as_deref(), Some("https://example.com/favicon.ico"));
}
