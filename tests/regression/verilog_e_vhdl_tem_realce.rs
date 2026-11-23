// Blocos de código Verilog, SystemVerilog e VHDL ganham realce de sintaxe (T3 #29261).
use crate::t3::realce::{conhece, linhas, Tom};

fn tons(lang: &str, code: &str) -> Vec<(Tom, String)> {
    linhas(lang, code).into_iter().flatten().collect()
}

#[test]
fn nomes_das_cercas_sao_reconhecidos() {
    for lang in ["verilog", "v", "vh", "systemverilog", "system-verilog", "System-Verilog", "sv", "svh", "vhdl", "vhd", "VHDL"] {
        assert!(conhece(lang), "{lang}");
    }
}

#[test]
fn amostras_do_t3_tem_palavra_chave_e_comentario() {
    for (lang, code, palavra, comentario) in [
        ("verilog", "module top(input wire clk);\n  reg [7:0] q; // count\nendmodule", "module", "// count"),
        ("systemverilog", "module top(input logic clk);\n  always_ff @(posedge clk) q <= 8'd1; // count\nendmodule", "always_ff", "// count"),
        ("vhdl", "entity top is\n  port (clk : in std_logic); -- clock\nend entity;", "entity", "-- clock"),
    ] {
        let t = tons(lang, code);
        assert!(t.contains(&(Tom::Palavra, palavra.to_owned())), "{lang}: {t:?}");
        assert!(t.contains(&(Tom::Comentario, comentario.to_owned())), "{lang}: {t:?}");
        let junto: String = linhas(lang, code).iter().map(|l| l.iter().map(|(_, s)| s.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n");
        assert_eq!(junto, code, "concatenar devolve o código");
    }
}

#[test]
fn vhdl_nao_diferencia_maiusculas() {
    assert!(tons("vhdl", "ENTITY top IS").contains(&(Tom::Palavra, "ENTITY".to_owned())));
}
