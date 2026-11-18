use crate::pick::read_context;
use std::io::{self, Read};

struct GrowingFile<'a>(&'a mut usize);

impl Read for GrowingFile<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        *self.0 += buffer.len();
        if *self.0 > 60_001 {
            return Err(io::Error::other("leitura acima do limite"));
        }
        buffer.fill(b'x');
        Ok(buffer.len())
    }
}

// O anexo lia todo o arquivo na memória antes de verificar a cota de bytes.
#[test]
fn arquivo_grande_vira_referencia_sem_leitura_ilimitada() {
    let mut bytes_read = 0;
    assert_eq!(read_context(GrowingFile(&mut bytes_read)).unwrap(), None);
    assert_eq!(bytes_read, 60_001);
}
