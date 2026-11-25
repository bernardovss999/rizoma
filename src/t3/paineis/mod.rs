//! Lógica dos painéis (v0.1.8): lista e detalhe de PR, visualizadores de arquivo, arquivos vistos.
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Cada arquivo lista as origens.
pub mod arquivos;
pub mod forja; // ENCAIXE v021-bugs: telas de pull requests e issues
pub mod arquivo_zip; // ENCAIXE paridade v0.1.9
pub mod rtf; // ENCAIXE paridade v0.1.9
pub mod tiff; // ENCAIXE paridade v0.1.9
pub mod odf_alt; // ENCAIXE paridade v0.1.9
pub mod pr_detalhe;
pub mod pr_lista;
pub mod pr_lista_apos_acao;
pub mod previa;
pub mod vistos;
