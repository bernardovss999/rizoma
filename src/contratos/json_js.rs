//! `JSON.parse` e `JSON.stringify(valor, null, 2)` com a semântica do JavaScript, para os portes
//! que reformatam texto de ferramenta: a ordem das chaves é a do texto (com as chaves de índice de
//! array primeiro, em ordem numérica, como num objeto JS), números viram `f64` e são escritos como
//! `Number.prototype.toString` (`1e+21`, `1e-7`, `0.1`), e chave repetida fica na primeira posição
//! com o último valor. O `serde_json` do projeto ordena as chaves, então não serve para isso.

use serde_json::Value;

