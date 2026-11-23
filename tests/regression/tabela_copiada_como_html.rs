// Tabela da conversa ganha "Copiar HTML": `<table>` com estilo embutido, cabeçalho e alinhamento (T3 #33286).
use crate::desktop::Desktop;
use crate::t3::markdown::{parse, Block};
use crate::t3::markdown_blocos::tabela_html;
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn html_da_tabela_tem_secoes_estilo_e_escape() {
    let blocos = parse("| Nome | Valor |\n|:---|---:|\n| a<b | 1 & 2 |\n| \"c\" | 3 |\n");
    let Some(Block::Table { header, align, rows }) = blocos.into_iter().next() else { panic!("esperava tabela") };
    let html = tabela_html(&header, &align, &rows);
    assert!(html.starts_with("<table dir=\"ltr\" style=\"border-collapse:collapse\">\n  <thead>\n    <tr><th "), "{html}");
    assert!(html.contains("font-weight:600;text-align:left\">Nome</th>"), "{html}");
    assert!(html.contains(";text-align:right\">Valor</th>"), "{html}");
    assert!(html.contains("<td style=\"border:1px solid #d0d7de;padding:6px 12px;vertical-align:top;text-align:left\">a&lt;b</td>"), "{html}");
    assert!(html.contains(">1 &amp; 2</td>"), "{html}");
    assert!(html.contains(">&quot;c&quot;</td>"), "{html}");
    assert!(html.ends_with("  </tbody>\n</table>"), "{html}");
}

#[test]
fn copia_usa_o_formato_html_do_windows() {
    let c = crate::desktop::copia_html::comando(std::path::Path::new("C:/tmp/it's.html"));
    let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(c.get_program(), "powershell.exe");
    assert!(args.last().unwrap().contains("Set-Clipboard -AsHtml"));
    assert!(args.last().unwrap().contains("'C:/tmp/it''s.html'"), "aspas simples dobradas: {args:?}");
}

#[test]
fn botao_copiar_html_aparece_na_tabela_da_resposta() {
    let raw = serde_json::json!({
        "id": "t-tabela", "title": "Tabela", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Monte a tabela.", "ok": true},
            {"role": "agent", "text": "| A | B |\n|---|---|\n| 1 | 2 |\n", "ok": true}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1200.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-tabela");
    h.run_steps(6);
    h.get_by_label("Copiar Markdown");
    h.get_by_label("Copiar CSV");
    h.get_by_label("Copiar HTML");
}
